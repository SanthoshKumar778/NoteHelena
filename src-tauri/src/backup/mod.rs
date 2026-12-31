mod archive;
mod restore;
#[cfg(test)]
mod tests;

use crate::storage::{
    ensure_directory, prepare_restored_database, read_active_profile, reject_link, supported_schema,
};
use anyhow::{ensure, Context, Result};
pub use archive::Kind;
use archive::{canonical_uuid, read_manifest, snapshot, verify_archive, Manifest};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, Metadata},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::SystemTime,
};
use uuid::Uuid;

const DATABASE: &str = "notehelena.sqlite3";
const KEEP_AUTOMATIC: usize = 7;
const MAX_METADATA: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Snapshot,
    Writing,
    Verifying,
    Staging,
    SafetyBackup,
    Cleanup,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressState {
    stage: Option<Stage>,
    bytes: u64,
    total: u64,
    revision: u64,
}

#[derive(Default)]
struct Progress(Mutex<ProgressState>);

impl Progress {
    fn begin(&self, stage: Stage, total: u64) {
        let mut value = self.0.lock().unwrap_or_else(|error| error.into_inner());
        *value = ProgressState {
            stage: Some(stage),
            total,
            bytes: 0,
            revision: value.revision,
        };
    }

    fn advance(&self, bytes: u64) {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .bytes += bytes;
    }

    fn finish(&self) {
        let mut value = self.0.lock().unwrap_or_else(|error| error.into_inner());
        *value = ProgressState {
            revision: value.revision + 1,
            ..ProgressState::default()
        };
    }
}

struct Operation<'a> {
    _lock: MutexGuard<'a, ()>,
    progress: &'a Progress,
}
impl Drop for Operation<'_> {
    fn drop(&mut self) {
        self.progress.finish();
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct Fingerprint {
    bytes: u64,
    modified: SystemTime,
}

impl Fingerprint {
    fn read(path: &Path) -> Result<Self> {
        let info = checked_file(path)?;
        Ok(Self {
            bytes: info.len(),
            modified: info.modified()?,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Receipt {
    id: String,
    kind: Kind,
    created_at: i64,
    schema_version: usize,
    path: PathBuf,
    verified: Option<Fingerprint>,
    #[serde(default)]
    verified_at: Option<i64>,
    size: u64,
}

impl Receipt {
    fn from_manifest(path: PathBuf, manifest: Manifest, verified: bool) -> Result<Self> {
        let stamp = Fingerprint::read(&path)?;
        Ok(Self {
            id: manifest.id,
            kind: manifest.kind,
            created_at: manifest.created_at,
            schema_version: manifest.schema_version,
            path,
            size: stamp.bytes,
            verified: verified.then_some(stamp),
            verified_at: verified.then(|| Utc::now().timestamp_millis()),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Verification {
    Verified,
    NeedsVerification,
    Unavailable,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupItem {
    id: String,
    kind: Kind,
    created_at: i64,
    schema_version: usize,
    filename: String,
    path: PathBuf,
    size: u64,
    verification: Verification,
    verified_at: Option<i64>,
}

impl From<&Receipt> for BackupItem {
    fn from(receipt: &Receipt) -> Self {
        let stamp = Fingerprint::read(&receipt.path).ok();
        let verification = match &stamp {
            Some(value) if Some(value) == receipt.verified.as_ref() => Verification::Verified,
            Some(_) => Verification::NeedsVerification,
            None => Verification::Unavailable,
        };
        Self {
            id: receipt.id.clone(),
            kind: receipt.kind,
            created_at: receipt.created_at,
            schema_version: receipt.schema_version,
            filename: receipt
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            path: receipt.path.clone(),
            size: stamp.map_or(receipt.size, |stamp| stamp.bytes),
            verification,
            verified_at: receipt.verified_at,
        }
    }
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomaticStatus {
    attempted_at: Option<i64>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    items: Vec<BackupItem>,
    database_bytes: Option<u64>,
    attachment_bytes: Option<u64>,
    automatic_bytes: u64,
    manual_bytes: u64,
    safety_bytes: u64,
    total_bytes: Option<u64>,
    free_bytes: Option<u64>,
    attachments_path: Option<PathBuf>,
    backups_path: PathBuf,
    manual_path: PathBuf,
    can_cleanup: bool,
    catalog_recovery: bool,
    retained_stages: usize,
    automatic: AutomaticStatus,
    pending: Option<restore::RestoreNotice>,
    last_restore: Option<restore::RestoreOutcome>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Folder {
    Attachments,
    Backups,
    Manual,
    RecoveryProfiles,
}

pub struct Backups {
    root: PathBuf,
    backups: PathBuf,
    work: PathBuf,
    gate: Mutex<()>,
    progress: Progress,
    automatic: Mutex<AutomaticStatus>,
}

impl Backups {
    pub fn new(root: &Path) -> Result<Self> {
        ensure_directory(root)?;
        let root = dunce::canonicalize(root)?;
        let backups = root.join("backups");
        let work = root.join("backup-work");
        for path in [&backups, &work, &root.join("profiles")] {
            ensure_directory(path)?;
        }
        Ok(Self {
            root,
            backups,
            work,
            gate: Mutex::default(),
            progress: Progress::default(),
            automatic: Mutex::default(),
        })
    }

    fn operation(&self) -> Result<Operation<'_>> {
        let lock = self
            .gate
            .try_lock()
            .map_err(|_| anyhow::anyhow!("A backup operation is already running."))?;
        Ok(Operation {
            _lock: lock,
            progress: &self.progress,
        })
    }

    pub fn progress(&self) -> ProgressState {
        *self
            .progress
            .0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    fn catalog_path(&self) -> PathBuf {
        self.backups.join("catalog.json")
    }

    fn catalog_recovery_path(&self) -> PathBuf {
        self.backups.join("catalog-recovery")
    }

    fn catalog_recovery(&self) -> bool {
        // Treat an unreadable recovery marker conservatively.
        !matches!(fs::symlink_metadata(self.catalog_recovery_path()),
            Err(error) if error.kind() == io::ErrorKind::NotFound)
    }

    fn read_catalog(&self) -> Result<Option<BTreeMap<String, Receipt>>> {
        checked_directory(&self.backups)?;
        let records: Option<BTreeMap<String, Receipt>> = read_json(&self.catalog_path())?;
        if let Some(records) = &records {
            ensure!(
                records.iter().all(|(id, receipt)| {
                    canonical_uuid(id)
                        && id == &receipt.id
                        && receipt.path.is_absolute()
                        && supported_schema(receipt.schema_version)
                        && DateTime::from_timestamp_millis(receipt.created_at)
                            .is_some_and(|stamp| (0..253402300800).contains(&stamp.timestamp()))
                }),
                "The backup catalog contains invalid records."
            );
        }
        Ok(records)
    }

    fn catalog(&self) -> Result<BTreeMap<String, Receipt>> {
        Ok(self.read_catalog()?.unwrap_or_default())
    }

    fn managed_archives(&self) -> Result<Vec<(String, PathBuf)>> {
        checked_directory(&self.backups)?;
        let mut archives = Vec::new();
        for entry in fs::read_dir(&self.backups)? {
            let path = entry?.path();
            let id = path
                .file_stem()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix("NoteHelena-"))
                .filter(|suffix| suffix.len() > 37)
                .and_then(|suffix| suffix.get(suffix.len() - 36..))
                .filter(|id| {
                    canonical_uuid(id) && path.extension().is_some_and(|ext| ext == "zip")
                });
            if let Some(id) = id {
                archives.push((id.to_owned(), path));
            }
        }
        archives.sort();
        Ok(archives)
    }

    // Hold the operation gate while replacing the catalog or validating its recovered contents.
    fn reconcile_catalog(&self) -> Result<()> {
        let path = self.catalog_path();
        match self.read_catalog() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) if !self.catalog_recovery() => return Ok(()),
            Ok(None) => {} // Interrupted between quarantine and publishing the rebuilt catalog.
            Err(error) => {
                if error
                    .chain()
                    .any(|cause| cause.downcast_ref::<io::Error>().is_some())
                {
                    return Err(error).context("The backup catalog could not be read safely.");
                }
                checked_file(&path)
                    .context("The backup catalog could not be quarantined safely.")?;
                atomic_file(
                    &self.catalog_recovery_path(),
                    b"Review recovered backups before cleanup.\n",
                )?;
                let quarantine = self
                    .backups
                    .join(format!("catalog.quarantine-{}.json", Uuid::new_v4()));
                fs::rename(&path, quarantine)
                    .context("Could not quarantine the damaged backup catalog.")?;
                sync_directory(&self.backups)?;
            }
        }

        let mut records = BTreeMap::new();
        for (id, path) in self.managed_archives()? {
            if records.contains_key(&id) {
                continue;
            }
            let checked = self.validate_file(&path, Some(&id));
            if let Ok(receipt) = checked {
                records.insert(id, receipt);
            }
        }
        write_json(&path, &records)
    }

    fn receipts(&self) -> Result<Vec<Receipt>> {
        let mut records = self.catalog()?;
        if !self.catalog_recovery() {
            for (id, path) in self.managed_archives()? {
                if records.contains_key(&id) {
                    continue;
                }
                if let Ok(manifest) = read_manifest(&path) {
                    if manifest.id == id {
                        if let Ok(receipt) = Receipt::from_manifest(path, manifest, false) {
                            records.insert(id, receipt);
                        }
                    }
                }
            }
        }
        let mut receipts: Vec<_> = records.into_values().collect();
        receipts.sort_by(|a, b| (b.created_at, &b.id).cmp(&(a.created_at, &a.id)));
        Ok(receipts)
    }

    fn receipt(&self, id: &str) -> Result<Receipt> {
        ensure!(canonical_uuid(id), "Invalid backup identifier.");
        self.receipts()?
            .into_iter()
            .find(|record| record.id == id)
            .context("The selected backup is unavailable.")
    }

    fn record(&self, receipt: Receipt) -> Result<BackupItem> {
        let mut catalog = self.catalog()?;
        let item = BackupItem::from(&receipt);
        catalog.insert(receipt.id.clone(), receipt);
        write_json(&self.catalog_path(), &catalog)?;
        Ok(item)
    }

    fn active_profile(&self) -> Result<Uuid> {
        read_active_profile(&self.root)
            .context("The active profile pointer is unavailable or invalid.")
    }

    fn profile_path(&self, id: Uuid) -> Result<PathBuf> {
        let profiles = self.root.join("profiles");
        checked_directory(&profiles)?;
        Ok(profiles.join(id.to_string()))
    }

    fn create(&self, kind: Kind, directory: &Path, now: DateTime<Utc>) -> Result<BackupItem> {
        let profile = self.profile_path(self.active_profile()?)?;
        checked_directory(&self.work)?;
        checked_directory(directory)?;
        let (path, manifest) =
            snapshot(&profile, &self.work, directory, kind, now, &self.progress)?;
        self.record(Receipt::from_manifest(path, manifest, true)?)
            .context("The archive was saved, but the backup library could not be updated. You can open the archive from its destination.")
    }

    pub fn create_manual(&self, directory: &Path) -> Result<BackupItem> {
        let _operation = self.operation()?;
        self.reconcile_catalog()?;
        ensure!(
            !self.pending_path().exists(),
            "Restart NoteHelena to apply the staged restore before creating another backup."
        );
        checked_directory(directory)?;
        let directory = dunce::canonicalize(directory)?;
        ensure!(
            !directory.starts_with(self.root.join("profiles"))
                && !directory.starts_with(&self.work),
            "Choose a folder outside the managed profiles and backup working folder."
        );
        self.create(Kind::Manual, &directory, Utc::now())
    }

    pub fn run_automatic(&self, now: DateTime<Utc>) -> Result<Option<BackupItem>> {
        let Ok(lock) = self.gate.try_lock() else {
            return Ok(None);
        };
        if self.pending_path().exists() {
            return Ok(None);
        }
        let recent_failure = {
            let state = self
                .automatic
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            state.error.is_some()
                && state
                    .attempted_at
                    .is_some_and(|time| now.timestamp_millis() - time < 15 * 60_000)
        };
        if recent_failure {
            return Ok(None);
        }
        let scheduled = (|| -> Result<_> {
            self.reconcile_catalog()?;
            let due_before = (now - TimeDelta::hours(24)).timestamp_millis();
            let receipts = self.receipts()?;
            let recent = receipts.iter().find(|receipt| {
                self.managed_automatic(receipt)
                    && receipt.created_at > due_before
                    && BackupItem::from(*receipt).verification != Verification::Unavailable
            });
            if let Some(recent) = recent {
                if BackupItem::from(recent).verification == Verification::Verified {
                    return Ok(None);
                }
                if let Ok(receipt) = self.validate_file(&recent.path, Some(&recent.id)) {
                    self.record(receipt)?;
                    return Ok(None);
                }
            }
            let item = self.create(Kind::Automatic, &self.backups, now)?;
            if !self.catalog_recovery() {
                self.remove_superseded()?;
            }
            Ok(Some(item))
        })();
        if !matches!(&scheduled, Ok(None)) {
            *self
                .automatic
                .lock()
                .unwrap_or_else(|error| error.into_inner()) = AutomaticStatus {
                attempted_at: Some(now.timestamp_millis()),
                error: scheduled.as_ref().err().map(error_message),
            };
        }
        if self.progress().stage.is_some() || scheduled.is_err() {
            self.progress.finish();
        }
        drop(lock);
        scheduled
    }

    fn managed_automatic(&self, receipt: &Receipt) -> bool {
        receipt.kind == Kind::Automatic
            && receipt.path.parent() == Some(self.backups.as_path())
            && receipt
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.starts_with("NoteHelena-automatic-")
                        && name.ends_with(&format!("-{}.zip", receipt.id))
                })
    }

    fn remove_superseded(&self) -> Result<usize> {
        let receipts = self.receipts()?;
        let candidates: Vec<_> = receipts
            .iter()
            .filter(|record| self.managed_automatic(record))
            .filter(|record| BackupItem::from(*record).verification != Verification::Unavailable)
            .collect();
        if candidates.len() <= KEEP_AUTOMATIC {
            return Ok(0);
        }
        let mut kept = 0;
        let mut removed = Vec::new();
        let mut catalog = self.catalog()?;
        for receipt in candidates {
            let stamp = Fingerprint::read(&receipt.path)?;
            let Ok(manifest) = verify_archive(&receipt.path, None, &self.progress, Stage::Cleanup)
            else {
                continue;
            };
            if manifest.id != receipt.id
                || manifest.kind != Kind::Automatic
                || receipt.verified.as_ref() != Some(&stamp)
            {
                continue;
            }
            if kept < KEEP_AUTOMATIC {
                kept += 1;
                continue;
            }
            ensure!(
                Fingerprint::read(&receipt.path)? == stamp,
                "An archive changed during cleanup. Try again."
            );
            fs::remove_file(&receipt.path).context(
                "Could not remove an eligible automatic backup. Check the folder permissions.",
            )?;
            removed.push(receipt.id.clone());
        }
        for id in &removed {
            catalog.remove(id);
        }
        if !removed.is_empty() {
            write_json(&self.catalog_path(), &catalog)?;
        }
        Ok(removed.len())
    }

    pub fn cleanup(&self) -> Result<usize> {
        let _operation = self.operation()?;
        self.reconcile_catalog()?;
        ensure!(
            self.pending()?.is_none(),
            "Restart to complete or cancel the staged restore before cleanup."
        );
        ensure!(
            self.snapshot_source_available(self.active_profile()?)?,
            "Recover your active profile before removing old backups."
        );
        let removed = self.remove_superseded()?;
        if self.catalog_recovery() {
            let marker = self.catalog_recovery_path();
            checked_file(&marker)?;
            fs::remove_file(marker)?;
            sync_directory(&self.backups)?;
        }
        Ok(removed)
    }

    fn validate_file(&self, path: &Path, id: Option<&str>) -> Result<Receipt> {
        let before = Fingerprint::read(path)?;
        checked_directory(&self.work)?;
        let staging = tempfile::tempdir_in(&self.work)?;
        let manifest =
            verify_archive(path, Some(staging.path()), &self.progress, Stage::Verifying)?;
        ensure!(
            id.is_none_or(|id| id == manifest.id),
            "This file is not the selected backup."
        );
        prepare_restored_database(&staging.path().join(DATABASE), manifest.schema_version)?;
        let receipt = Receipt::from_manifest(path.to_path_buf(), manifest, true)?;
        ensure!(
            receipt.verified.as_ref() == Some(&before),
            "The archive changed during verification."
        );
        Ok(receipt)
    }

    pub fn verify(&self, id: &str) -> Result<BackupItem> {
        let _operation = self.operation()?;
        self.reconcile_catalog()?;
        let mut receipt = self.receipt(id)?;
        // A failed re-verification must not remain marked verified.
        let verified = match self.validate_file(&receipt.path, Some(id)) {
            Ok(verified) => verified,
            Err(error) => {
                receipt.verified = None;
                if self.catalog_recovery() {
                    let mut catalog = self.catalog()?;
                    catalog.remove(id);
                    write_json(&self.catalog_path(), &catalog)?;
                } else {
                    self.record(receipt)?;
                }
                return Err(error);
            }
        };
        self.record(verified)
    }

    pub fn register(&self, path: &Path) -> Result<BackupItem> {
        let _operation = self.operation()?;
        self.reconcile_catalog()?;
        checked_file(path)?;
        let path = dunce::canonicalize(path)?;
        ensure!(
            !path.starts_with(self.root.join("profiles")) && !path.starts_with(&self.work),
            "Choose a backup outside the managed profiles and backup working folder."
        );
        let receipt = self.validate_file(&path, None)?;
        if let Ok(existing) = self.receipt(&receipt.id) {
            ensure!(
                existing.path == path || !existing.path.exists(),
                "This backup is already in the library."
            );
        }
        self.record(receipt)
    }

    fn default_manual_folder(&self, receipts: &[Receipt]) -> PathBuf {
        receipts
            .iter()
            .filter(|record| record.kind == Kind::Manual)
            .find_map(|record| {
                record
                    .path
                    .parent()
                    .filter(|path| checked_directory(path).is_ok())
                    .map(Path::to_path_buf)
            })
            .unwrap_or_else(|| self.backups.clone())
    }

    pub fn folder(&self, folder: Folder) -> Result<PathBuf> {
        let path = match folder {
            Folder::Attachments => {
                let profile = self.profile_path(self.active_profile()?)?;
                checked_directory(&profile)?;
                profile.join("attachments")
            }
            Folder::Backups => self.backups.clone(),
            Folder::RecoveryProfiles => self.root.join("profiles"),
            Folder::Manual => self.default_manual_folder(&self.receipts()?),
        };
        checked_directory(&path)?;
        Ok(path)
    }

    pub fn overview(&self) -> Result<Overview> {
        if !matches!(self.read_catalog(), Ok(Some(_)))
            && (self.catalog_recovery() || self.catalog_path().symlink_metadata().is_ok())
        {
            let _operation = self.operation()?;
            self.reconcile_catalog()?;
        }
        let receipts = self.receipts()?;
        let items: Vec<_> = receipts.iter().map(BackupItem::from).collect();
        let usage = |kind| {
            items
                .iter()
                .filter(|item| item.kind == kind && item.verification != Verification::Unavailable)
                .map(|item| item.size)
                .sum::<u64>()
        };
        let can_cleanup = receipts
            .iter()
            .zip(&items)
            .filter(|(receipt, item)| {
                self.managed_automatic(receipt) && item.verification == Verification::Verified
            })
            .count()
            > KEEP_AUTOMATIC;
        let attachments_path = self.folder(Folder::Attachments).ok();
        let database_bytes = self
            .active_profile()
            .ok()
            .and_then(|id| self.profile_path(id).ok())
            .filter(|profile| checked_directory(profile).is_ok())
            .and_then(|profile| {
                database_paths(&profile)
                    .iter()
                    .map(|path| measured_size(path))
                    .sum::<Result<u64>>()
                    .ok()
            });
        let attachment_bytes = attachments_path
            .as_deref()
            .map(tree_size)
            .transpose()
            .ok()
            .flatten();
        let external_bytes: u64 = items
            .iter()
            .filter(|item| {
                !item.path.starts_with(&self.root) && item.verification != Verification::Unavailable
            })
            .map(|item| item.size)
            .sum();
        let automatic = self
            .automatic
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let pending = self.pending()?;
        let retained_stages = self.retained_stages(pending.as_ref());
        Ok(Overview {
            database_bytes,
            attachment_bytes,
            automatic_bytes: usage(Kind::Automatic),
            manual_bytes: usage(Kind::Manual),
            safety_bytes: usage(Kind::Safety),
            total_bytes: tree_size(&self.root)
                .ok()
                .map(|bytes| bytes.saturating_add(external_bytes)),
            free_bytes: fs2::available_space(&self.root).ok(),
            manual_path: self.default_manual_folder(&receipts),
            backups_path: self.backups.clone(),
            attachments_path,
            can_cleanup,
            catalog_recovery: self.catalog_recovery(),
            automatic: AutomaticStatus {
                attempted_at: automatic.attempted_at,
                error: automatic.error.clone(),
            },
            pending: pending.map(|pending| pending.notice),
            retained_stages,
            last_restore: read_json(&self.result_path()).ok().flatten(),
            items,
        })
    }
}

pub fn diagnostic_class(error: &anyhow::Error) -> &'static str {
    for cause in error.chain() {
        if let Some(error) = cause.downcast_ref::<io::Error>() {
            return match error.kind() {
                io::ErrorKind::StorageFull => "disk_full",
                io::ErrorKind::PermissionDenied => "permission_denied",
                io::ErrorKind::NotFound => "file_unavailable",
                _ => "io_error",
            };
        }
        if let Some(error) = cause.downcast_ref::<rusqlite::Error>() {
            return if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull) {
                "disk_full"
            } else {
                "sqlite_error"
            };
        }
    }
    "operation_failed"
}

pub fn error_message(error: &anyhow::Error) -> String {
    if diagnostic_class(error) == "disk_full" {
        return "The destination does not have enough free space. Free space or choose a different folder.".into();
    }
    format!("{error:#}")
}

fn checked_directory(path: &Path) -> Result<()> {
    reject_link(path)?;
    ensure!(
        fs::metadata(path)
            .with_context(|| format!("Cannot access folder {}", path.display()))?
            .is_dir(),
        "The selected location is not a folder."
    );
    Ok(())
}

fn checked_file(path: &Path) -> Result<Metadata> {
    reject_link(path)?;
    let meta =
        fs::metadata(path).with_context(|| format!("Cannot access file {}", path.display()))?;
    ensure!(meta.is_file(), "The selected path is not a regular file.");
    Ok(meta)
}

fn database_paths(profile: &Path) -> [PathBuf; 4] {
    [
        DATABASE,
        "notehelena.sqlite3-wal",
        "notehelena.sqlite3-shm",
        "notehelena.sqlite3-journal",
    ]
    .map(|name| profile.join(name))
}

fn check_database_paths(profile: &Path) -> Result<()> {
    for path in database_paths(profile) {
        reject_link(&path)?;
    }
    Ok(())
}

fn measured_size(path: &Path) -> Result<u64> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.is_file() && reject_link(path).is_ok() => Ok(info.len()),
        Ok(_) => Ok(0),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error.into()),
    }
}

fn tree_size(root: &Path) -> Result<u64> {
    let mut pending = vec![root.to_path_buf()];
    let mut bytes = 0_u64;
    while let Some(path) = pending.pop() {
        match fs::read_dir(&path) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry?;
                    let path = entry.path();
                    let file_type = match entry.file_type() {
                        Ok(file_type) => file_type,
                        Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                        Err(error) => return Err(error.into()),
                    };
                    if file_type.is_dir() && reject_link(&path).is_ok() {
                        pending.push(path);
                    } else {
                        bytes = bytes.saturating_add(measured_size(&path)?);
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(bytes)
}

fn check_space(free: u64, bytes: u64) -> Result<()> {
    ensure!(
        free >= bytes.saturating_add(4 * 1024 * 1024),
        "There is not enough free space for this operation. Free space or choose another folder."
    );
    Ok(())
}

fn ensure_space(path: &Path, bytes: u64) -> Result<()> {
    match fs2::available_space(path) {
        Ok(free) => check_space(free, bytes),
        Err(error) if error.kind() == io::ErrorKind::Unsupported => Ok(()),
        Err(error) => Err(error).context("Could not check free space on the selected drive."),
    }
}

fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        File::open(path)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    reject_link(path)?;
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        metadata.is_file() && metadata.len() <= MAX_METADATA,
        "A backup metadata file is invalid."
    );
    let file = File::open(path)?;
    let mut data = Vec::new();
    file.take(MAX_METADATA + 1).read_to_end(&mut data)?;
    ensure!(
        data.len() as u64 <= MAX_METADATA,
        "A backup metadata file is too large."
    );
    Ok(Some(
        serde_json::from_slice(&data).context("Could not read the backup metadata.")?,
    ))
}

fn write_json(path: &Path, data: &impl Serialize) -> Result<()> {
    let content = serde_json::to_vec(data)?;
    ensure!(
        content.len() as u64 <= MAX_METADATA,
        "The backup library is too large."
    );
    atomic_file(path, &content)
}

fn atomic_file(path: &Path, data: &[u8]) -> Result<()> {
    atomic_copy(path, data)
}

fn atomic_copy(path: &Path, mut source: impl Read) -> Result<()> {
    reject_link(path)?;
    let parent = path
        .parent()
        .context("The managed path has no parent folder.")?;
    checked_directory(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    io::copy(&mut source, &mut file)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    sync_directory(parent)?;
    Ok(())
}
