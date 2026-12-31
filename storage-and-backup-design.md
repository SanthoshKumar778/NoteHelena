# Storage and backup design

New Windows installations use `%LOCALAPPDATA%\NoteHelena\data\`. Existing pre-release installations with data under `%LOCALAPPDATA%\com.notehelena.desktop\` continue using that location when the new location has no active profile. This preserves absolute paths in existing backup catalogs. On other platforms, NoteHelena uses Tauri's app-local data directory. Each profile keeps its SQLite database and attachment bytes together. The active profile is chosen by a local pointer. Backup archives live outside profile directories.

| Path under app-local data | Purpose |
| --- | --- |
| `active-profile` | Atomic pointer to the active profile UUID |
| `profiles/<profile-id>/notehelena.sqlite3` | Authoritative database and SQLite-managed sidecars |
| `profiles/<profile-id>/attachments/<attachment-id>` | Attachment bytes named by canonical UUID |
| `profiles/<profile-id>/staging/` | Profile-local staging for future attachment imports |
| `backups/` | Automatic backups, pre-restore safety backups, default manual destination, and the backup library |
| `backup-work/` | Temporary SQLite snapshots and verification work |
| `pending-restore.json` and `last-restore.json` | Restart recovery request and outcome |
| `active-profile.recovery-<id>` | Original bytes of a damaged regular pointer file preserved before switching |
| `backups/catalog.quarantine-<id>.json` and `backups/catalog-recovery` | Preserved catalog metadata and a persistent pause on automatic cleanup |

## Backup policy

The automatic scheduler checks at startup and once a minute while the desktop app is open. It creates a backup when the last verified managed automatic backup is at least 24 hours old. The same backup-operation lock guards automatic runs, manual runs, explicit verification, staging, and cleanup. A failed automatic attempt is reported in Settings and retried after a 15-minute interval. The scheduler pauses while a restore is staged.

NoteHelena uses SQLite's Online Backup API on a separate read connection with a consistent WAL snapshot. Journal reads and writes continue while Rust generates and verifies the backup. Every managed UUID-named attachment file is included. Unrecognized or linked entries and changes during the copy cause the backup to fail without publishing a new archive. Phase 8 backs up and restores attachment bytes and exposes their folder. An attachment import, reference, and deletion workflow remains future work.

Format 1 is a ZIP archive containing a self-contained database, attachment bytes, and a versioned JSON manifest. The manifest contains the backup UUID, type, UTC creation time, SQLite schema version, and byte count and SHA-256 digest for each file. Files use stored ZIP entries and support ZIP64. NoteHelena checks destination space, verifies the SQLite schema and integrity, flushes the temporary archive, checks the archived bytes, and publishes under a timestamped, collision-resistant name without overwriting. Archives support profiles up to 64 GiB and 100,000 database and attachment entries. They hold readable personal data and inherit the destination's operating-system access controls.

After a new automatic archive verifies, retention rechecks the managed automatic archives. It deletes a superseded archive only after keeping seven newer verified ones. Manual and safety backups are exempt, and cleanup leaves changed or unreadable archives available for inspection. Manual backups use a native destination picker and may go to a different drive. Settings can verify and register an existing ZIP chosen through the native file picker. The list reports each file's last known verification state. The library marks matching stored receipts as cached and shows the last successful verification time when recorded. Older receipts have an unknown verification time until checked again. A changed size or modification time requires a new check. Explicit Verify runs through archive and SQLite verification and records the check time. Restore validates its source independently of the cache.

## Restore sequence

1. In Settings, choose a backup and explicitly confirm the restore. Rust checks schema compatibility, archive and file checksums, allowed names, regular file types, duplicate paths, restore size, and available space. It extracts to a separate profile on the app-data volume, validates SQLite and its references, applies supported migrations, and checks the FTS5 index. It records the staged profile and its checksums without changing the live pointer.
2. Close and reopen NoteHelena. Startup rechecks the staged database, attachment checksums, and the previously observed profile pointer. A healthy active database still requires a verified safety snapshot, including commits made after staging. A missing or confirmed-corrupt active database skips the snapshot. Permission failures, file locks, and unsupported active SQLite versions stop activation so recovery can be retried safely.
3. The window shows restore progress while storage is unavailable. Startup publishes the validated profile pointer atomically and checks that the profile opens with the expected NoteHelena schema and data integrity. It reinstates the original pointer state if reopening fails. Existing profile directories and archives stay in place. With a missing pointer and existing profiles, startup keeps storage unavailable until recovery. A damaged regular pointer is copied and verified before it can be replaced. Links and unexpected file types require operator inspection.
4. Settings reports the result and allows cancellation before restart. Cancellation removes a staged directory only when its ownership marker and file checks still match, it has no extra files, and the original archive is still verified against the staged record. Settings identifies preserved staged copies and opens the profiles folder for manual recovery. Abandoned or failed stages and unrecognized files are preserved. A malformed staged restore record is quarantined. Failed staging or activation leaves the original profile and source archive available for another attempt. Inspect retained staging directories and pointer copies manually.

Format 1 accepts NoteHelena SQLite schemas 1 through 6. Schema 6 remains the live version. Before activation, staging validates the original schema, checks SQLite and foreign-key integrity, migrates the copy, and checks its FTS data. Raw pre-migration SQLite copies remain available for manual recovery. The Settings restore workflow accepts NoteHelena ZIP archives.

## Catalog recovery

If catalog metadata is malformed, the service marks cleanup paused and moves the invalid catalog to a unique quarantine file. It discovers app-named archives in the managed backup directory without relying on catalog entries. The service validates each discovered ZIP and opens and checks its SQLite copy before writing a new catalog. Partial, invalid, and temporarily unreadable archives remain on disk. They can be selected for fresh verification after the underlying problem is resolved. External manual archives are untouched and can be reconnected with **Find backup file**. Their old registration metadata stays in quarantine.

Automatic backups can resume with a healthy profile. Automatic removal remains paused across restarts until the user reviews the recovered library and confirms cleanup. The existing seven-verified-copy minimum still applies. If permissions or a sharing lock block quarantine or catalog publication, retry after access is restored. Settings keeps the native file chooser visible even if the overview fails.

## Storage accounting

The database figure includes active SQLite sidecars. The attachment folder belongs to the profile. The app includes its UUID-named files in archives and exposes the folder through Settings. There is no activity-level attachment manager or metadata. Settings displays active attachment bytes and available automatic, manual, and safety archive bytes. Total usage includes managed app data, retained profiles, and registered archives outside the app-data folder. Storage totals that cannot be measured are marked unavailable. Free space refers to the app-data drive. Manual backup creation separately checks the chosen destination. Settings opens the resolved attachments, managed backups, and last manual destination folders through the operating system.

## Deployment and recovery verification

Windows builds use a per-user NSIS installer. Phase 14 tests the active SQLite profile and compares SHA-256 hashes of stored attachment files and verified automatic archives after the Phase 8 upgrade and after removal and reinstallation. The Windows Rust suite exercises activation while the old database is held under an exclusive Windows file lock and verifies a retry after the lock is released. The Linux desktop regression checks damaged catalog and pointer recovery, including preservation of staged files after a failed restart and successfully retrying from the same archive. [Windows installation guide](WINDOWS_INSTALLATION.md) · [Release-readiness report](FINAL_RELEASE_READINESS.md)

Keep a verified manual archive on a separate drive when preparing to move a profile or recover from disk failure. If Windows denies access during recovery, close programs holding the files open, correct access with the device administrator, and retry from Settings. Leave the retained profile directories, quarantined metadata, and valid archives in place until you have verified the restored records and an independent archive. The release checks use temporary profiles and simulate selected filesystem failures. Power-loss testing on a Windows client and recovery under restricted device policies remain open.

See [architecture](architecture.md), [database design](database-design.md), and [testing strategy](testing-strategy.md).
