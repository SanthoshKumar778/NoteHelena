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

## Backup policy

The automatic scheduler checks at startup and once a minute while the desktop app is open. It creates a backup when the last verified managed automatic backup is at least 24 hours old. The same backup-operation lock guards automatic runs, manual runs, explicit verification, staging, and cleanup. A failed automatic attempt is reported in Settings and retried after a 15-minute interval. The scheduler pauses while a restore is staged.

NoteHelena uses SQLite's Online Backup API on a separate read connection with a consistent WAL snapshot. Journal reads and writes continue while Rust generates and verifies the backup. Every managed UUID-named attachment file is included. Unrecognized or linked entries and changes during the copy cause the backup to fail without publishing a new archive. Phase 8 backs up and restores attachment bytes and exposes their folder. An attachment import, reference, and deletion workflow remains future work.

Format 1 is a ZIP archive containing a self-contained database, attachment bytes, and a versioned JSON manifest. The manifest contains the backup UUID, type, UTC creation time, SQLite schema version, and byte count and SHA-256 digest for each file. Files use stored ZIP entries and support ZIP64. NoteHelena checks destination space, verifies the SQLite schema and integrity, flushes the temporary archive, checks the archived bytes, and publishes under a timestamped, collision-resistant name without overwriting. Archives support profiles up to 64 GiB and 100,000 database and attachment entries. They hold readable personal data and inherit the destination's operating-system access controls.

After a new automatic archive verifies, retention rechecks the managed automatic archives. It deletes a superseded archive only after keeping seven newer verified ones. Manual and safety backups are exempt, and cleanup leaves changed or unreadable archives available for inspection. Manual backups use a native destination picker and may go to a different drive. Settings can verify and register an existing ZIP chosen through the native file picker. The list reports each file's last known verification state. A changed size or modification time marks it for re-verification.

## Restore sequence

1. In Settings, choose a backup and explicitly confirm the restore. Rust checks schema compatibility, archive and file checksums, allowed names, regular file types, duplicate paths, restore size, and available space. It extracts to a separate profile on the app-data volume, validates SQLite and its references, applies supported migrations, and checks the FTS5 index. It records the staged profile and its checksums without changing the live pointer.
2. Close and reopen NoteHelena. Before opening the working SQLite connection, startup rechecks the staged profile and takes a verified safety backup of the current profile. This includes committed changes made after staging. If the safety backup cannot be verified, the live profile stays active.
3. Startup switches the active-profile pointer atomically and checks that the restored profile opens. If reopening fails, it reinstates the previous pointer. The previous profile and the safety archive are retained. A restart interrupted after the pointer switch checks the restored profile and can still roll back. Settings reports the result and allows cancelling a staged restore before restart. Cancellation removes only a copy that the app marked as disposable. An unrecognized staged directory stays intact.

Format 1 currently accepts NoteHelena SQLite schemas 1 through 5. Schema 5 remains the live database version. Raw SQLite files created before migrations remain in the managed backup folder as migration recovery copies. Restore through Settings uses ZIP archives. The safety-backup requirement applies even when the current database is damaged.

## Storage accounting

The database figure includes active SQLite sidecars. Settings displays active attachment bytes and available automatic, manual, and safety archive bytes. Total usage includes managed app data, retained profiles, and registered archives outside the app-data folder. Free space refers to the app-data drive. Manual backup creation separately checks the chosen destination. Settings opens the resolved attachments, managed backups, and last manual destination folders through the operating system.

Windows builds use a per-user NSIS installer. Installer operations are configured to preserve the current and legacy data locations. Review the native Windows results in the [installation guide](WINDOWS_INSTALLATION.md).

See [architecture](architecture.md), [database design](database-design.md), and [testing strategy](testing-strategy.md).
