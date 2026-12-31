use super::{
    archive::{hash_file, verify_archive, FileRecord},
    atomic_copy, atomic_file, check_database_paths, checked_directory, read_json, sync_directory,
    write_json, Backups, Kind, Stage, DATABASE,
};
use crate::storage::{
    active_database_is_consistent, prepare_restored_database, read_active_profile, verify_snapshot,
    Storage,
};
use anyhow::{anyhow, ensure, Context, Result};
use chrono::Utc;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io,
    path::PathBuf,
};
use uuid::Uuid;

const STAGING_MARKER: &str = ".notehelena-restore-stage";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RestoreNotice {
    pub(super) filename: String,
    created_at: i64,
}

#[derive(Deserialize, Serialize)]
struct RestoreSource {
    id: String,
    files: Vec<FileRecord>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct PendingRestore {
    previous: String,
    #[serde(default)]
    damaged_pointer: Option<FileRecord>,
    staged: String,
    version: usize,
    files: Vec<FileRecord>,
    #[serde(default)]
    source: Option<RestoreSource>,
    pub(super) notice: RestoreNotice,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RestoreOutcome {
    completed: bool,
    message: String,
}

#[derive(Debug, Eq, PartialEq)]
enum ProfilePointer {
    Active(Uuid),
    Missing,
    Damaged(FileRecord),
}

impl ProfilePointer {
    fn from_pending(pending: &PendingRestore) -> Result<Self> {
        if let Some(file) = &pending.damaged_pointer {
            ensure!(
                pending.previous.is_empty(),
                "The original profile pointer record is invalid."
            );
            Ok(Self::Damaged(file.clone()))
        } else if pending.previous.is_empty() {
            Ok(Self::Missing)
        } else {
            Ok(Self::Active(Uuid::parse_str(&pending.previous)?))
        }
    }
}

impl Backups {
    pub(super) fn pending_path(&self) -> PathBuf {
        self.root.join("pending-restore.json")
    }
    pub(super) fn result_path(&self) -> PathBuf {
        self.root.join("last-restore.json")
    }

    pub(super) fn pending(&self) -> Result<Option<PendingRestore>> {
        read_json(&self.pending_path())
    }

    pub fn stage_restore(&self, id: &str, confirmed: bool) -> Result<()> {
        ensure!(confirmed, "Confirm the restore before proceeding.");
        let _operation = self.operation()?;
        ensure!(
            self.pending()?.is_none(),
            "A restore is already staged. Restart NoteHelena to apply it."
        );
        self.reconcile_catalog()?;
        let receipt = self.receipt(id)?;
        let previous = self.pointer_state()?;
        let staged = Uuid::new_v4();
        let destination = self.profile_path(staged)?;
        let profiles = destination
            .parent()
            .context("The profiles folder is unavailable.")?;
        let temporary = tempfile::Builder::new()
            .prefix(".restore-")
            .tempdir_in(profiles)?;
        let manifest = verify_archive(
            &receipt.path,
            Some(temporary.path()),
            &self.progress,
            Stage::Staging,
        )?;
        ensure!(manifest.id == id, "This file is not the selected backup.");
        let version =
            prepare_restored_database(&temporary.path().join(DATABASE), manifest.schema_version)?;
        fs::create_dir(temporary.path().join("staging"))?;
        atomic_file(
            &temporary.path().join(STAGING_MARKER),
            staged.to_string().as_bytes(),
        )?;
        let files = manifest
            .files
            .iter()
            .map(|file| {
                if file.name == DATABASE {
                    hash_file(&temporary.path().join(DATABASE), DATABASE)
                } else {
                    Ok(file.clone())
                }
            })
            .collect::<Result<Vec<_>>>()?;
        sync_directory(&temporary.path().join("attachments"))?;
        sync_directory(temporary.path())?;
        if let ProfilePointer::Damaged(expected) = &previous {
            self.preserve_pointer(staged, expected)?;
        }
        ensure!(
            self.pointer_state()? == previous,
            "The active profile changed while staging the restore."
        );
        fs::rename(temporary.path(), &destination)
            .context("Could not publish the staged profile.")?;
        sync_directory(profiles)?;
        let notice = RestoreNotice {
            filename: receipt
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            created_at: manifest.created_at,
        };
        write_json(
            &self.pending_path(),
            &PendingRestore {
                previous: match &previous {
                    ProfilePointer::Active(id) => id.to_string(),
                    _ => String::new(),
                },
                damaged_pointer: match previous {
                    ProfilePointer::Damaged(file) => Some(file),
                    _ => None,
                },
                staged: staged.to_string(),
                version,
                files,
                source: Some(RestoreSource {
                    id: manifest.id,
                    files: manifest.files,
                }),
                notice,
            },
        )?;
        Ok(())
    }

    pub fn cancel_restore(&self) -> Result<()> {
        let _operation = self.operation()?;
        let pending = self.pending()?.context("No restore is staged.")?;
        let (previous, staged) = ids(&pending)?;
        ensure!(
            self.pointer_state()? == previous,
            "The restore cannot be cancelled after activation."
        );
        fs::remove_file(self.pending_path())?;
        sync_directory(&self.root)?;
        let directory = self.profile_path(staged)?;
        checked_directory(&directory)?;
        let marker = directory.join(STAGING_MARKER);
        // Older builds did not identify disposable copies. Leave those profiles intact.
        if !owned_stage(&marker, staged) || !self.is_disposable_stage(&pending, &directory) {
            return Ok(());
        }
        fs::remove_dir_all(directory)
            .context("The restore was cancelled, but the staged copy could not be removed.")?;
        Ok(())
    }

    fn is_disposable_stage(&self, pending: &PendingRestore, directory: &std::path::Path) -> bool {
        let proved = (|| -> Result<()> {
            let source = pending
                .source
                .as_ref()
                .context("No original archive recorded.")?;
            let receipt = self.receipt(&source.id)?;
            let archive = verify_archive(&receipt.path, None, &self.progress, Stage::Verifying)?;
            ensure!(
                archive.id == source.id && archive.files == source.files,
                "The original archive changed."
            );
            ensure!(
                fs::read_dir(directory)?.count() == 4,
                "The staged profile has additional files."
            );
            checked_directory(&directory.join("staging"))?;
            ensure!(
                fs::read_dir(directory.join("staging"))?.next().is_none(),
                "The staging folder is not empty."
            );
            self.verify_staged_files(pending, directory)
        })();
        proved.is_ok()
    }

    pub fn restore_requested(&self) -> bool {
        !matches!(fs::symlink_metadata(self.pending_path()), Err(error) if error.kind() == io::ErrorKind::NotFound)
    }

    pub(super) fn retained_stages(&self, pending: Option<&PendingRestore>) -> usize {
        let active = self.active_profile().ok();
        let directory = self.root.join("profiles");
        if checked_directory(&directory).is_err() {
            return 0;
        }
        let Ok(profiles) = fs::read_dir(directory) else {
            return 0;
        };
        profiles
            .flatten()
            .filter(|entry| {
                let name = entry.file_name();
                let Some(name) = name.to_str() else {
                    return false;
                };
                let Ok(id) = Uuid::parse_str(name) else {
                    return false;
                };
                super::canonical_uuid(name)
                    && Some(id) != active
                    && !pending.is_some_and(|pending| pending.staged == name)
                    && checked_directory(&entry.path()).is_ok()
                    && owned_stage(&entry.path().join(STAGING_MARKER), id)
            })
            .count()
    }

    // Called before the app opens its working SQLite connection.
    pub fn restore_on_startup(&self) -> Result<()> {
        if !self.restore_requested() {
            return Ok(());
        }
        let _operation = self.operation()?;
        let pending = match self.pending() {
            Ok(Some(pending)) => pending,
            Ok(None) => return Ok(()),
            Err(error) => {
                if error
                    .chain()
                    .any(|cause| cause.downcast_ref::<io::Error>().is_some())
                {
                    return Err(error);
                }
                super::checked_file(&self.pending_path())?;
                write_json(&self.result_path(), &RestoreOutcome {
                    completed: false,
                    message: "Could not read the staged restore record. Existing profiles were preserved. Choose a backup and stage it again.".into(),
                })?;
                fs::rename(
                    self.pending_path(),
                    self.root.join(format!(
                        "pending-restore.quarantine-{}.json",
                        Uuid::new_v4()
                    )),
                )?;
                sync_directory(&self.root)?;
                return Err(error);
            }
        };
        let outcome = self.activate(&pending);
        let notice = match &outcome {
            Ok(safety_backup) => RestoreOutcome {
                completed: true,
                message: if *safety_backup {
                    "Restore completed. Your previous profile and its safety backup are available for recovery."
                } else {
                    "Restore completed. Existing profile files were preserved for manual recovery."
                }.into(),
            },
            Err(error) => RestoreOutcome {
                completed: false,
                message: format!("Could not restore the backup. {error:#}"),
            },
        };
        write_json(&self.result_path(), &notice)?;
        fs::remove_file(self.pending_path())?;
        sync_directory(&self.root)?;
        outcome.map(|_| ())
    }

    fn activate(&self, pending: &PendingRestore) -> Result<bool> {
        let (previous, staged) = ids(pending)?;
        let active = self.pointer_state()?;
        if active == ProfilePointer::Active(staged) {
            // The pointer switch was published before the previous process could acknowledge it.
            if let Err(error) = self.validate_open(staged) {
                self.rollback_pointer(&previous, staged)?;
                return Err(error).context(
                    "The restored database could not open. The previous pointer was reinstated.",
                );
            }
            self.mark_activated(staged);
            return Ok(false);
        }
        ensure!(
            active == previous,
            "The original profile changed before restart. The staged restore was skipped."
        );
        let stage = self.profile_path(staged)?;
        self.verify_staged_files(pending, &stage)?;
        {
            let database = Connection::open_with_flags(
                stage.join(DATABASE),
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )?;
            verify_snapshot(&database, pending.version)?;
        }
        let safety_backup = match previous {
            ProfilePointer::Active(id) => self.snapshot_source_available(id)?,
            _ => false,
        };
        if safety_backup {
            self.reconcile_catalog()?;
            self.progress.begin(Stage::SafetyBackup, 0);
            self.create(Kind::Safety, &self.backups, Utc::now())
                .context("The current profile could not be backed up safely. It remains active.")?;
        }

        ensure!(
            self.pointer_state()? == previous,
            "The active profile changed during restore."
        );
        if let ProfilePointer::Damaged(expected) = &previous {
            ensure!(
                hash_file(&self.pointer_copy(staged), "active-profile")? == *expected,
                "The preserved profile pointer is unavailable or changed."
            );
        }
        if let Err(error) = self.switch_profile(staged) {
            if self
                .pointer_state()
                .is_ok_and(|state| state == ProfilePointer::Active(staged))
            {
                self.rollback_pointer(&previous, staged)?;
            }
            return Err(error).context("Could not activate the staged profile.");
        }
        if let Err(error) = self.validate_open(staged) {
            self.rollback_pointer(&previous, staged)?;
            return Err(error).context(
                "The restored database could not open. The previous pointer was reinstated.",
            );
        }
        self.mark_activated(staged);
        Ok(safety_backup)
    }

    fn mark_activated(&self, staged: Uuid) {
        if let Ok(stage) = self.profile_path(staged) {
            let marker = stage.join(STAGING_MARKER);
            if owned_stage(&marker, staged) && fs::remove_file(marker).is_ok() {
                let _ = sync_directory(&stage);
            }
        }
    }

    fn verify_staged_files(&self, pending: &PendingRestore, stage: &std::path::Path) -> Result<()> {
        checked_directory(stage)?;
        checked_directory(&stage.join("attachments"))?;
        checked_directory(&stage.join("staging"))?;
        check_database_paths(stage)?;
        let contents = fs::read_dir(stage.join("attachments"))?.count();
        ensure!(
            contents + 1 == pending.files.len(),
            "The staged profile has unexpected attachments."
        );
        self.progress.begin(Stage::Verifying, 0);
        let mut names = BTreeSet::new();
        for file in &pending.files {
            ensure!(
                names.insert(file.name.as_str()),
                "The staged profile has duplicate entries."
            );
            ensure!(
                file.name == DATABASE
                    || file
                        .name
                        .strip_prefix("attachments/")
                        .is_some_and(super::canonical_uuid),
                "The staged profile contains an invalid path."
            );
            let current = hash_file(&stage.join(&file.name), &file.name)?;
            ensure!(
                current.bytes == file.bytes && current.sha256 == file.sha256,
                "The staged profile changed. Select and stage the backup again."
            );
        }
        ensure!(
            names.contains(DATABASE),
            "The staged database is missing from the restore record."
        );
        Ok(())
    }

    pub(super) fn snapshot_source_available(&self, id: Uuid) -> Result<bool> {
        let profile = self.profile_path(id)?;
        super::reject_link(&profile)?;
        check_database_paths(&profile)?;
        let path = profile.join(DATABASE);
        match fs::metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => {
                return Err(error).context("Could not access the current database safely.")
            }
            Ok(info) if info.is_file() && info.len() == 0 => return Ok(false),
            Ok(info) => ensure!(
                info.is_file(),
                "The current database path is not a regular file."
            ),
        }
        let check = (|| -> Result<bool> {
            let connection = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )?;
            connection.busy_timeout(std::time::Duration::from_secs(5))?;
            active_database_is_consistent(&connection)
        })();
        match check {
            Ok(result) => Ok(result),
            Err(error)
                if matches!(
                    error
                        .downcast_ref::<rusqlite::Error>()
                        .and_then(rusqlite::Error::sqlite_error_code),
                    Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(error)
                .context("The current database could not be checked safely. It remains active."),
        }
    }

    fn validate_open(&self, staged: Uuid) -> Result<()> {
        let storage =
            Storage::open_profile(&self.root, staged, false).map_err(|error| anyhow!("{error}"))?;
        verify_snapshot(&storage.connection, storage.schema_version()?)?;
        storage.close()?;
        Ok(())
    }

    fn pointer_state(&self) -> Result<ProfilePointer> {
        let path = self.root.join("active-profile");
        super::reject_link(&path)?;
        match read_active_profile(&self.root) {
            Ok(id) => Ok(ProfilePointer::Active(id)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(ProfilePointer::Missing),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                Ok(ProfilePointer::Damaged(hash_file(&path, "active-profile")?))
            }
            Err(error) => {
                Err(error).context("The active profile pointer could not be read safely.")
            }
        }
    }

    fn pointer_copy(&self, staged: Uuid) -> PathBuf {
        self.root.join(format!("active-profile.recovery-{staged}"))
    }

    fn preserve_pointer(&self, staged: Uuid, expected: &FileRecord) -> Result<()> {
        let mut copy = tempfile::NamedTempFile::new_in(&self.root)?;
        io::copy(
            &mut File::open(self.root.join("active-profile"))?,
            &mut copy,
        )?;
        copy.as_file().sync_all()?;
        ensure!(
            hash_file(copy.path(), "active-profile")? == *expected,
            "The damaged profile pointer changed while staging the restore."
        );
        copy.persist_noclobber(self.pointer_copy(staged))?;
        sync_directory(&self.root)?;
        Ok(())
    }

    fn rollback_pointer(&self, previous: &ProfilePointer, staged: Uuid) -> Result<()> {
        ensure!(
            self.pointer_state()? == ProfilePointer::Active(staged),
            "The profile pointer changed after activation."
        );
        match previous {
            ProfilePointer::Active(id) => self.switch_profile(*id),
            ProfilePointer::Missing => {
                fs::remove_file(self.root.join("active-profile"))?;
                Ok(sync_directory(&self.root)?)
            }
            ProfilePointer::Damaged(expected) => {
                let copy = self.pointer_copy(staged);
                ensure!(
                    hash_file(&copy, "active-profile")? == *expected,
                    "The preserved profile pointer changed."
                );
                atomic_copy(&self.root.join("active-profile"), File::open(copy)?)
            }
        }
        .context("Could not reinstate the previous profile pointer.")
    }

    fn switch_profile(&self, profile: Uuid) -> Result<()> {
        atomic_file(
            &self.root.join("active-profile"),
            format!("{profile}\n").as_bytes(),
        )
    }
}

fn ids(pending: &PendingRestore) -> Result<(ProfilePointer, Uuid)> {
    let previous = ProfilePointer::from_pending(pending)?;
    let staged = Uuid::parse_str(&pending.staged)?;
    ensure!(
        previous != ProfilePointer::Active(staged),
        "The staged and active profile IDs cannot match."
    );
    Ok((previous, staged))
}

fn owned_stage(marker: &std::path::Path, staged: Uuid) -> bool {
    super::checked_file(marker).is_ok_and(|info| info.len() == 36)
        && fs::read_to_string(marker).is_ok_and(|id| id == staged.to_string())
}
