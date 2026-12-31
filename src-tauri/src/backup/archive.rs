use super::{
    checked_directory, checked_file, ensure_space, Fingerprint, Progress, Stage, DATABASE,
};
use crate::storage::{copy_snapshot, supported_schema, verify_snapshot};
use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
};
use uuid::Uuid;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MAX_FILES: usize = 100_000;
const MAX_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
const MANIFEST: &str = "manifest.json";
const FORMAT: u8 = 1;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Automatic,
    Manual,
    Safety,
}

impl Kind {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Manual => "manual",
            Self::Safety => "safety",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileRecord {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    pub format: u8,
    pub id: String,
    pub kind: Kind,
    pub created_at: i64,
    pub schema_version: usize,
    pub files: Vec<FileRecord>,
}

pub(super) fn canonical_uuid(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|id| id.to_string() == value)
}

fn allowed_name(name: &str) -> bool {
    name == DATABASE
        || name
            .strip_prefix("attachments/")
            .is_some_and(canonical_uuid)
}

fn validate_manifest(manifest: &Manifest) -> Result<u64> {
    ensure!(
        manifest.format == FORMAT,
        "This backup uses an unsupported archive format."
    );
    ensure!(
        canonical_uuid(&manifest.id),
        "The backup identifier is invalid."
    );
    ensure!(
        chrono::DateTime::from_timestamp_millis(manifest.created_at)
            .is_some_and(|stamp| stamp.timestamp() >= 0 && stamp.timestamp() < 253402300800),
        "The backup timestamp is invalid."
    );
    ensure!(
        supported_schema(manifest.schema_version),
        "This backup uses an unsupported SQLite schema version."
    );
    ensure!(
        !manifest.files.is_empty() && manifest.files.len() <= MAX_FILES,
        "The backup file count is out of range."
    );
    let mut names = BTreeSet::new();
    let mut bytes = 0_u64;
    for file in &manifest.files {
        ensure!(
            allowed_name(&file.name),
            "The backup contains an unexpected file path."
        );
        ensure!(
            names.insert(file.name.as_str()),
            "The backup contains duplicate file paths."
        );
        ensure!(
            file.sha256.len() == 64 && file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "A backup checksum is invalid."
        );
        bytes = bytes.saturating_add(file.bytes);
        ensure!(
            bytes <= MAX_BYTES,
            "The backup exceeds the supported 64 GiB size."
        );
    }
    ensure!(names.contains(DATABASE), "The backup database is missing.");
    Ok(bytes)
}

fn open_archive(path: &Path) -> Result<ZipArchive<File>> {
    let info = checked_file(path)?;
    ensure!(
        info.len() <= MAX_BYTES + MAX_MANIFEST + 128 * 1024 * 1024,
        "The archive exceeds the supported size."
    );
    ZipArchive::new(File::open(path)?).context("Could not read the NoteHelena ZIP archive.")
}

// ZIP readers may collapse duplicate central-directory names. Count the raw
// headers before relying on indexed access to the entries.
fn check_zip_directory(archive: ZipArchive<File>) -> Result<ZipArchive<File>> {
    let expected = archive.len();
    ensure!(
        archive.offset() == 0 && expected <= MAX_FILES + 1,
        "The ZIP directory is invalid."
    );
    let start = archive.central_directory_start();
    let mut file = BufReader::new(archive.into_inner());
    file.seek(SeekFrom::Start(start))?;
    for _ in 0..expected {
        let mut header = [0_u8; 46];
        file.read_exact(&mut header)?;
        ensure!(
            &header[..4] == b"PK\x01\x02",
            "The ZIP directory is invalid."
        );
        let length = [28, 30, 32]
            .into_iter()
            .map(|index| i64::from(u16::from_le_bytes([header[index], header[index + 1]])))
            .sum();
        file.seek(SeekFrom::Current(length))?;
    }
    let mut end = [0_u8; 4];
    file.read_exact(&mut end)?;
    ensure!(
        &end == b"PK\x05\x06" || &end == b"PK\x06\x06",
        "The backup contains duplicate or unexpected ZIP entries."
    );
    Ok(ZipArchive::new(file.into_inner())?)
}

fn plain_file<R: Read>(entry: &zip::read::ZipFile<'_, R>) -> bool {
    entry.is_file()
        && entry.compression() == CompressionMethod::Stored
        && entry
            .unix_mode()
            .is_none_or(|mode| matches!(mode & 0o170000, 0 | 0o100000))
}

fn manifest_from(archive: &mut ZipArchive<File>) -> Result<Manifest> {
    ensure!(
        archive.len() <= MAX_FILES + 1,
        "The backup file count is out of range."
    );
    let mut entry = archive
        .by_name(MANIFEST)
        .context("The backup manifest is missing.")?;
    ensure!(
        plain_file(&entry) && entry.size() <= MAX_MANIFEST,
        "The backup manifest is invalid."
    );
    let mut json = Vec::new();
    entry
        .by_ref()
        .take(MAX_MANIFEST + 1)
        .read_to_end(&mut json)?;
    ensure!(
        json.len() as u64 <= MAX_MANIFEST,
        "The backup manifest is too large."
    );
    let manifest = serde_json::from_slice(&json).context("The backup manifest is invalid.")?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

pub(super) fn read_manifest(path: &Path) -> Result<Manifest> {
    manifest_from(&mut open_archive(path)?)
}

fn transfer(
    mut reader: impl Read,
    mut writer: impl Write,
    limit: u64,
    mut advance: impl FnMut(u64),
) -> Result<(u64, String)> {
    let mut buffer = vec![0; 128 * 1024];
    let mut digest = Sha256::new();
    let mut bytes = 0;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        bytes += read as u64;
        ensure!(
            bytes <= limit,
            "A backup file changed size during the operation."
        );
        let data = &buffer[..read];
        digest.update(data);
        writer.write_all(data)?;
        advance(read as u64);
    }
    Ok((bytes, format!("{:x}", digest.finalize())))
}

pub(super) fn verify_archive(
    path: &Path,
    target: Option<&Path>,
    progress: &Progress,
    stage: Stage,
) -> Result<Manifest> {
    let mut archive = check_zip_directory(open_archive(path)?)?;
    let manifest = manifest_from(&mut archive)?;
    let total = validate_manifest(&manifest)?;
    ensure!(
        archive.len() == manifest.files.len() + 1,
        "The backup contains unexpected or duplicate entries."
    );
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        ensure!(
            plain_file(&entry),
            "The backup contains an unsupported or duplicate ZIP entry."
        );
    }
    if let Some(target) = target {
        ensure_space(target, total)?;
        fs::create_dir(target.join("attachments"))?;
    }
    progress.begin(stage, total);
    for file in &manifest.files {
        let entry = archive.by_name(&file.name)?;
        ensure!(
            entry.size() == file.bytes,
            "A backup file does not match its recorded size."
        );
        let (bytes, digest) = if let Some(target) = target {
            let output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target.join(&file.name))?;
            let result = transfer(entry, &output, file.bytes, |count| progress.advance(count))?;
            output.sync_all()?;
            result
        } else {
            transfer(entry, io::sink(), file.bytes, |count| {
                progress.advance(count)
            })?
        };
        ensure!(
            bytes == file.bytes && digest == file.sha256,
            "A backup checksum did not match. The archive is damaged."
        );
    }
    Ok(manifest)
}

pub(super) fn hash_file(path: &Path, name: &str) -> Result<FileRecord> {
    let info = checked_file(path)?;
    let (bytes, sha256) = transfer(File::open(path)?, io::sink(), info.len(), |_| {})?;
    ensure!(
        bytes == info.len(),
        "The staged profile changed during verification."
    );
    Ok(FileRecord {
        name: name.into(),
        bytes,
        sha256,
    })
}

pub(super) fn snapshot(
    profile: &Path,
    workspace: &Path,
    directory: &Path,
    kind: Kind,
    now: chrono::DateTime<chrono::Utc>,
    progress: &Progress,
) -> Result<(std::path::PathBuf, Manifest)> {
    progress.begin(Stage::Snapshot, 0);
    checked_directory(profile)?;
    let attachments = profile.join("attachments");
    checked_directory(&attachments)?;
    let mut blobs = Vec::new();
    let mut attachment_bytes = 0_u64;
    for entry in fs::read_dir(&attachments)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_str().filter(|name| canonical_uuid(name)).context(
            "The attachments folder contains an unexpected file. The backup was not created.",
        )?;
        let path = entry.path();
        let stamp = Fingerprint::read(&path)?;
        attachment_bytes = attachment_bytes.saturating_add(stamp.bytes);
        blobs.push((format!("attachments/{name}"), path, stamp));
        ensure!(
            blobs.len() < MAX_FILES && attachment_bytes <= MAX_BYTES,
            "The attachment collection exceeds the supported backup limits."
        );
    }
    blobs.sort_by(|a, b| a.0.cmp(&b.0));

    let database = profile.join(DATABASE);
    checked_file(&database)?;
    super::check_database_paths(profile)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let source = Connection::open_with_flags(database, flags)?;
    source.busy_timeout(std::time::Duration::from_secs(5))?;
    source.execute_batch("BEGIN")?;
    let schema_version: usize =
        source.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let pages: u64 = source.pragma_query_value(None, "page_count", |row| row.get(0))?;
    let page_size: u64 = source.pragma_query_value(None, "page_size", |row| row.get(0))?;
    let database_bytes = pages.saturating_mul(page_size);
    ensure!(
        database_bytes.saturating_add(attachment_bytes) <= MAX_BYTES,
        "The profile exceeds the supported backup size."
    );
    ensure_space(workspace, database_bytes)?;
    let staged = tempfile::NamedTempFile::new_in(workspace)?;
    let mut connection =
        Connection::open_with_flags(staged.path(), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    copy_snapshot(&source, &mut connection)?;
    drop(source);
    verify_snapshot(&connection, schema_version)?;
    connection.close().map_err(|(_, error)| error)?;

    let files = std::iter::once((
        DATABASE.into(),
        staged.path().to_path_buf(),
        Fingerprint::read(staged.path())?,
    ))
    .chain(blobs);
    let total = database_bytes.saturating_add(attachment_bytes);
    let overhead = (MAX_MANIFEST / 2).min((files.size_hint().0 as u64).saturating_mul(600));
    ensure_space(directory, total.saturating_add(overhead))?;
    let mut temporary = tempfile::Builder::new()
        .prefix(".notehelena-backup-")
        .tempfile_in(directory)?;
    let id = Uuid::new_v4().to_string();
    let mut manifest = Manifest {
        format: FORMAT,
        id,
        kind,
        created_at: now.timestamp_millis(),
        schema_version,
        files: Vec::new(),
    };

    progress.begin(Stage::Writing, total);
    let mut archive = ZipWriter::new(temporary.as_file_mut());
    for (name, path, stamp) in files {
        ensure!(
            Fingerprint::read(&path)? == stamp,
            "A backup file changed before it could be copied."
        );
        let expected = stamp.bytes;
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(expected >= u64::from(u32::MAX))
            .unix_permissions(0o600);
        archive.start_file(&name, options)?;
        let (bytes, sha256) = transfer(File::open(&path)?, &mut archive, expected, |count| {
            progress.advance(count)
        })?;
        ensure!(
            bytes == expected && Fingerprint::read(&path)? == stamp,
            "An attachment changed during backup. Try again."
        );
        manifest.files.push(FileRecord {
            name,
            bytes,
            sha256,
        });
    }
    validate_manifest(&manifest)?;
    archive.start_file(
        MANIFEST,
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
    )?;
    serde_json::to_writer(&mut archive, &manifest)?;
    archive.finish()?;
    temporary.as_file().sync_all()?;
    verify_archive(temporary.path(), None, progress, Stage::Verifying)?;

    let name = format!(
        "NoteHelena-{}-{}-{}.zip",
        kind.label(),
        now.format("%Y%m%dT%H%M%SZ"),
        manifest.id
    );
    let path = directory.join(name);
    temporary
        .persist_noclobber(&path)
        .context("Could not publish the backup without overwriting another file.")?;
    super::sync_directory(directory)?;
    Ok((path, manifest))
}
