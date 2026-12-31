use super::{
    archive::{hash_file, verify_archive, FileRecord},
    atomic_file, check_database_paths, checked_directory, read_json, sync_directory, write_json,
    Backups, Kind, Stage, DATABASE,
};
use crate::storage::{prepare_restored_database, verify_snapshot, Storage};
use anyhow::{anyhow, ensure, Context, Result};
use chrono::Utc;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use uuid::Uuid;

const STAGING_MARKER: &str = ".notehelena-restore-stage";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RestoreNotice {
    pub(super) filename: String,
    created_at: i64,
}

#[derive(Deserialize, Serialize)]
pub(super) struct PendingRestore {
    previous: String,
    staged: String,
    version: usize,
    files: Vec<FileRecord>,
    pub(super) notice: RestoreNotice,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RestoreOutcome {
    completed: bool,
    message: String,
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
        let receipt = self.receipt(id)?;
        let previous = self.active_profile()?;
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
                previous: previous.to_string(),
                staged: staged.to_string(),
                version,
                files,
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
            self.active_profile()? == previous && previous != staged,
            "The restore cannot be cancelled after activation."
        );
        fs::remove_file(self.pending_path())?;
        sync_directory(&self.root)?;
        let directory = self.profile_path(staged)?;
        checked_directory(&directory)?;
        let marker = directory.join(STAGING_MARKER);
        // Older builds did not identify disposable copies. Leave those profiles intact.
        if !owned_stage(&marker, staged) {
            return Ok(());
        }
        fs::remove_dir_all(directory)
            .context("The restore was cancelled, but the staged copy could not be removed.")?;
        Ok(())
    }

    // Called before the app opens its working SQLite connection.
    pub fn restore_on_startup(&self) -> Result<()> {
        let Some(pending) = self.pending()? else {
            return Ok(());
        };
        let _operation = self.operation()?;
        let outcome = self.activate(&pending);
        let notice = match &outcome {
            Ok(()) => RestoreOutcome { completed: true, message: "Restore completed. Your previous profile and its safety backup are available for recovery.".into() },
            Err(error) => RestoreOutcome { completed: false, message: format!("Could not restore the backup. {error:#}") },
        };
        write_json(&self.result_path(), &notice)?;
        fs::remove_file(self.pending_path())?;
        sync_directory(&self.root)?;
        outcome
    }

    fn activate(&self, pending: &PendingRestore) -> Result<()> {
        let (previous, staged) = ids(pending)?;
        let active = self.active_profile()?;
        if active == staged {
            // A restart may have interrupted the final acknowledgement after the pointer switch.
            return self.test_or_rollback(previous, staged);
        }
        ensure!(
            active == previous,
            "The original profile changed before restart. The staged restore was skipped."
        );
        let stage = self.profile_path(staged)?;
        checked_directory(&stage)?;
        checked_directory(&stage.join("attachments"))?;
        checked_directory(&stage.join("staging"))?;
        check_database_paths(&stage)?;
        let contents = fs::read_dir(stage.join("attachments"))?.count();
        ensure!(
            contents + 1 == pending.files.len(),
            "The staged profile has unexpected attachments."
        );
        self.progress.begin(Stage::Verifying, 0);
        for file in &pending.files {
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
        {
            let database = Connection::open_with_flags(
                stage.join(DATABASE),
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )?;
            verify_snapshot(&database, pending.version)?;
        }
        self.progress.begin(Stage::SafetyBackup, 0);
        self.create(Kind::Safety, &self.backups, Utc::now())
            .context("The current profile could not be backed up safely. It remains active.")?;

        let marker = stage.join(STAGING_MARKER);
        if owned_stage(&marker, staged) {
            fs::remove_file(marker)?;
            sync_directory(&stage)?;
        }
        if let Err(error) = self.switch_profile(staged) {
            if self.active_profile().ok() == Some(staged) {
                self.switch_profile(previous)
                    .context("Could not reinstate the previous profile pointer.")?;
            }
            return Err(error).context("Could not activate the staged profile.");
        }
        self.test_or_rollback(previous, staged)
    }

    fn test_or_rollback(&self, previous: Uuid, staged: Uuid) -> Result<()> {
        let reopened = Storage::open_profile(&self.root, staged, false)
            .map_err(|error| anyhow!("{error}"))
            .and_then(|storage| Ok(storage.close()?));
        if let Err(error) = reopened {
            self.switch_profile(previous)
                .context("Could not reinstate the previous profile pointer.")?;
            return Err(error).context(
                "The restored database could not open. The previous profile was reinstated.",
            );
        }
        Ok(())
    }

    fn switch_profile(&self, profile: Uuid) -> Result<()> {
        atomic_file(
            &self.root.join("active-profile"),
            format!("{profile}\n").as_bytes(),
        )
    }
}

fn ids(pending: &PendingRestore) -> Result<(Uuid, Uuid)> {
    let previous = Uuid::parse_str(&pending.previous)?;
    let staged = Uuid::parse_str(&pending.staged)?;
    ensure!(
        previous != staged,
        "The staged and active profile IDs cannot match."
    );
    Ok((previous, staged))
}

fn owned_stage(marker: &std::path::Path, staged: Uuid) -> bool {
    super::checked_file(marker).is_ok_and(|info| info.len() == 36)
        && fs::read_to_string(marker).is_ok_and(|id| id == staged.to_string())
}
