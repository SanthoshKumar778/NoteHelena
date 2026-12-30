# Storage and backup design

Resolve Tauri's app-local data directory on Windows using a stable application identifier. Keep each profile's SQLite database and attachments together. Place backup archives outside profile directories so a restore or damaged profile cannot overwrite them.

| Path under app-local data | Purpose |
| --- | --- |
| active-profile | Atomic pointer to the current profile ID |
| profiles/<profile-id>/notehelena.sqlite3 | Authoritative database and SQLite-managed sidecars |
| profiles/<profile-id>/attachments/<attachment-id> | Immutable bytes named by generated UUID |
| profiles/<profile-id>/staging/ | Interrupted imports and temporary work |
| backups/ | Default local backup destination |

## Attachment lifecycle

Stream a selected local file into staging, enforce size limits, calculate its digest, flush it, and publish it on the same volume before committing its metadata. A failed database commit can leave an orphan file. Reconcile under the profile-operation gate on startup by removing abandoned staging files and collecting unreferenced blobs. Deletion commits metadata first, then collects bytes. A referenced but missing file appears as a storage error and blocks creation of a complete backup. Resolve paths from validated IDs, reject links and reparse points in managed paths, and treat the original filename as display metadata.

## Backup

Run automatic backups when the app is open and the last verified automatic backup is at least 24 hours old. Check at startup and periodically during the session. Retain the seven newest verified automatic backups and prune only after a new archive verifies. Manual backups run on demand to a user-selected local destination and are exempt from automatic retention. Surface the last successful backup, skipped or failed runs, and the destination in Settings. Users can select a separate local drive for protection against laptop-drive failure.

Under the operation gate, capture SQLite via its Online Backup API and stage every referenced immutable attachment from that snapshot. Archive the staged data after releasing the gate. Use ZIP with a versioned manifest recording format, schema version, creation time, file sizes, and SHA-256 digests. Verify the archive and publish by same-directory rename from a temporary file. Interrupted or failed runs leave the last verified backup available. Backups contain readable personal data and inherit OS access controls. Checksums detect corruption.

## Restore

Use a user-confirmed full-profile replacement. Before activation, verify format and supported schema, reject duplicate or unexpected paths, traversal, links, and oversized entries, and check available disk space. Unpack to a new profile on the managed volume, validate SQLite and every attachment reference and digest, and migrate if needed. Create a verified pre-restore backup of the current profile. For a damaged profile that cannot be backed up, preserve its directory and require explicit confirmation before continuing.

Quiesce operations, close SQLite handles, and atomically replace the active-profile pointer with the staged profile ID using Windows-compatible file replacement. Flush staged files before publishing the pointer. On reopen failure switch back where possible and retain the previous profile for recovery. Test interruption before and after activation. Revalidate the backup destination after restoring and fall back to the default if it is unavailable.

See [database design](database-design.md) and [testing strategy](testing-strategy.md).
