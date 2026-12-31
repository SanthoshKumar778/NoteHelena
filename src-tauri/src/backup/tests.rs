use super::*;
use crate::storage::Storage;
use rusqlite::Connection;
use std::io::{Seek, SeekFrom, Write};

fn fixture() -> (tempfile::TempDir, Backups, Storage) {
    let root = tempfile::tempdir().unwrap();
    let storage = Storage::open(root.path()).unwrap();
    let backups = Backups::new(root.path()).unwrap();
    (root, backups, storage)
}

fn now() -> DateTime<Utc> {
    "2026-05-22T14:20:00Z".parse().unwrap()
}

fn set(storage: &Storage, value: &str) {
    storage.connection.execute(
        "INSERT INTO settings VALUES ('backup-test',?1) ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json", [value],
    ).unwrap();
}

fn value(storage: &Storage) -> String {
    storage
        .connection
        .query_row(
            "SELECT value_json FROM settings WHERE key='backup-test'",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn automatic_waits_24_hours_persists_across_restart_and_retains_seven() {
    let (root, mut backups, storage) = fixture();
    set(&storage, "42");
    let manual = backups.create_manual(&backups.backups).unwrap();
    let first = backups.run_automatic(now()).unwrap().unwrap();
    assert_eq!(first.verification, Verification::Verified);
    assert!(backups.run_automatic(now()).unwrap().is_none());
    drop(backups);
    backups = Backups::new(root.path()).unwrap();
    assert!(backups
        .run_automatic(now() + TimeDelta::hours(23))
        .unwrap()
        .is_none());
    for day in 1..=9 {
        assert!(backups
            .run_automatic(now() + TimeDelta::days(day))
            .unwrap()
            .is_some());
    }
    let library = backups.overview().unwrap();
    let automatic: Vec<_> = library
        .items
        .iter()
        .filter(|item| item.kind == Kind::Automatic)
        .collect();
    assert_eq!(automatic.len(), 7);
    assert_eq!(
        automatic.last().unwrap().created_at,
        (now() + TimeDelta::days(3)).timestamp_millis()
    );
    assert!(automatic
        .iter()
        .all(|item| item.verification == Verification::Verified));
    assert!(!first.path.exists());
    assert!(manual.path.is_file());
    assert!(!library.can_cleanup);
    assert_eq!(backups.cleanup().unwrap(), 0);
}

#[test]
fn manual_backup_reads_committed_wal_and_restores_attachments_with_safety_snapshot() {
    let (root, backups, storage) = fixture();
    let previous = backups.active_profile().unwrap();
    let original = backups.profile_path(previous).unwrap();
    let attachment = Uuid::new_v4().to_string();
    set(&storage, "42");
    fs::write(
        original.join("attachments").join(&attachment),
        b"photo bytes",
    )
    .unwrap();
    let external = tempfile::tempdir().unwrap();
    let outside = dunce::canonicalize(external.path()).unwrap();

    // The connection writing the profile stays open with an uncommitted value.
    storage
        .connection
        .execute_batch(
            "BEGIN IMMEDIATE; UPDATE settings SET value_json='100' WHERE key='backup-test';",
        )
        .unwrap();
    let archived = backups.create_manual(&outside).unwrap();
    assert_eq!(archived.path.parent(), Some(outside.as_path()));
    assert_eq!(
        backups.verify(&archived.id).unwrap().verification,
        Verification::Verified
    );
    let another = backups.create_manual(&outside).unwrap();
    assert_ne!(archived.path, another.path);
    storage.connection.execute_batch("COMMIT").unwrap();
    assert_eq!(value(&storage), "100");
    let later = Uuid::new_v4().to_string();
    fs::write(original.join("attachments").join(&later), b"later").unwrap();

    let usage = backups.overview().unwrap();
    assert_eq!(usage.attachment_bytes, Some(16));
    assert!(usage.database_bytes.is_some_and(|bytes| bytes > 0) && usage.free_bytes.is_some());
    assert_eq!(usage.manual_bytes, archived.size + another.size);
    assert!(
        usage.total_bytes.unwrap()
            >= usage.attachment_bytes.unwrap() + usage.database_bytes.unwrap() + usage.manual_bytes
    );

    assert!(backups.stage_restore(&archived.id, false).is_err());
    backups.stage_restore(&archived.id, true).unwrap();
    assert_eq!(backups.active_profile().unwrap(), previous);
    assert_eq!(value(&storage), "100");
    set(&storage, "101");
    storage.close().unwrap();
    let backups = Backups::new(root.path()).unwrap();
    backups.restore_on_startup().unwrap();
    let active = backups.active_profile().unwrap();
    assert_ne!(active, previous);
    let restored = Storage::open(root.path()).unwrap();
    assert_eq!(value(&restored), "42");
    let current = backups.profile_path(active).unwrap().join("attachments");
    assert_eq!(fs::read(current.join(&attachment)).unwrap(), b"photo bytes");
    assert!(!current.join(&later).exists());
    assert!(original.join("attachments").join(&later).exists());
    let safety = backups
        .overview()
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.kind == Kind::Safety)
        .unwrap();
    assert_eq!(safety.verification, Verification::Verified);
    backups.stage_restore(&safety.id, true).unwrap();
    restored.close().unwrap();
    backups.restore_on_startup().unwrap();
    let restored = Storage::open(root.path()).unwrap();
    assert_eq!(value(&restored), "101");
}

#[test]
fn restore_rejects_corrupt_archives_and_changed_staging_without_touching_live_data() {
    let (root, backups, storage) = fixture();
    set(&storage, "1");
    let bad = backups.create_manual(&backups.backups).unwrap();
    let good = backups.create_manual(&backups.backups).unwrap();
    let mut file = File::options().write(true).open(&bad.path).unwrap();
    file.seek(SeekFrom::Start(512)).unwrap();
    file.write_all(b"corruption").unwrap();
    drop(file);
    assert!(backups.verify(&bad.id).is_err());
    assert!(backups.stage_restore(&bad.id, true).is_err());
    assert!(!backups.pending_path().exists());

    backups.stage_restore(&good.id, true).unwrap();
    let profile = backups.active_profile().unwrap();
    let pending: serde_json::Value = read_json(&backups.pending_path()).unwrap().unwrap();
    let staged = pending["staged"].as_str().unwrap();
    let db = root.path().join("profiles").join(staged).join(DATABASE);
    File::options()
        .write(true)
        .open(db)
        .unwrap()
        .set_len(0)
        .unwrap();
    set(&storage, "2");
    storage.close().unwrap();
    assert!(backups.restore_on_startup().is_err());
    assert_eq!(backups.active_profile().unwrap(), profile);
    assert!(!backups.pending_path().exists());
    let outcome: serde_json::Value = read_json(&backups.result_path()).unwrap().unwrap();
    assert_eq!(outcome["completed"], false);
    assert_eq!(value(&Storage::open(root.path()).unwrap()), "2");
}

#[test]
fn interrupted_activation_rolls_back_a_failed_reopen_and_cancel_removes_only_staged_copy() {
    let (root, backups, storage) = fixture();
    set(&storage, "7");
    let previous = backups.active_profile().unwrap();
    let archive = backups.create_manual(&backups.backups).unwrap();
    backups.stage_restore(&archive.id, true).unwrap();
    backups.cancel_restore().unwrap();
    assert_eq!(
        fs::read_dir(root.path().join("profiles")).unwrap().count(),
        1
    );
    assert!(archive.path.exists());
    assert_eq!(value(&storage), "7");

    backups.stage_restore(&archive.id, true).unwrap();
    storage.close().unwrap();
    let pending: serde_json::Value = read_json(&backups.pending_path()).unwrap().unwrap();
    let staged = pending["staged"].as_str().unwrap();
    // Simulate interruption after the pointer changed and a failed database reopen.
    atomic_file(&root.path().join("active-profile"), staged.as_bytes()).unwrap();
    fs::remove_file(root.path().join("profiles").join(staged).join(DATABASE)).unwrap();
    assert!(backups.restore_on_startup().is_err());
    assert_eq!(backups.active_profile().unwrap(), previous);
    assert_eq!(value(&Storage::open(root.path()).unwrap()), "7");
}

#[test]
fn cleanup_keeps_the_only_valid_backup_and_skips_changed_or_unverified_archives() {
    let (_root, backups, _storage) = fixture();
    let valid = backups.run_automatic(now()).unwrap().unwrap();
    for i in 1..=8 {
        let copy = backups
            .create(
                Kind::Automatic,
                &backups.backups,
                now() + TimeDelta::days(i),
            )
            .unwrap();
        File::options()
            .append(true)
            .open(copy.path)
            .unwrap()
            .write_all(b"changed")
            .unwrap();
    }
    assert_eq!(backups.cleanup().unwrap(), 0);
    assert!(valid.path.exists());
    assert_eq!(
        backups
            .overview()
            .unwrap()
            .items
            .into_iter()
            .filter(|item| item.verification == Verification::Verified)
            .count(),
        1
    );
}

#[test]
fn rejects_invalid_destinations_and_reports_space_errors_without_publishing() {
    let (root, backups, _storage) = fixture();
    let file = root.path().join("not-a-folder");
    fs::write(&file, b"preserve").unwrap();
    assert!(backups.create_manual(&file).is_err());
    assert!(backups
        .create_manual(&root.path().join("profiles"))
        .is_err());
    assert!(check_space(10, 15)
        .unwrap_err()
        .to_string()
        .contains("not enough free space"));
    assert!(
        error_message(&io::Error::from(io::ErrorKind::StorageFull).into()).contains("free space")
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let external = tempfile::tempdir().unwrap();
        let link = root.path().join("linked-folder");
        symlink(external.path(), &link).unwrap();
        assert!(backups.create_manual(&link).is_err());
        fs::set_permissions(external.path(), fs::Permissions::from_mode(0o500)).unwrap();
        let probe = File::create(external.path().join("permission-probe"));
        if probe
            .as_ref()
            .is_err_and(|error| error.kind() == io::ErrorKind::PermissionDenied)
        {
            let failed = backups.create_manual(external.path());
            fs::set_permissions(external.path(), fs::Permissions::from_mode(0o700)).unwrap();
            assert!(error_message(&failed.unwrap_err())
                .to_lowercase()
                .contains("permission denied"));
        }
        fs::set_permissions(external.path(), fs::Permissions::from_mode(0o700)).unwrap();
    }
    assert!(backups.overview().unwrap().items.is_empty());
    assert_eq!(fs::read(file).unwrap(), b"preserve");
}

fn write_fixture_zip(path: &Path, manifest: &archive::Manifest, entries: &[(&str, &[u8])]) {
    use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, data) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.start_file("manifest.json", options).unwrap();
    serde_json::to_writer(&mut zip, manifest).unwrap();
    zip.finish().unwrap();
}

fn fixture_manifest(version: usize, database: archive::FileRecord) -> archive::Manifest {
    archive::Manifest {
        format: 1,
        id: Uuid::new_v4().to_string(),
        kind: Kind::Manual,
        created_at: now().timestamp_millis(),
        schema_version: version,
        files: vec![database],
    }
}

#[test]
fn restores_supported_old_schema_and_rejects_incompatible_schema_or_paths() {
    let (root, backups, storage) = fixture();
    set(&storage, "5");
    let workspace = tempfile::tempdir().unwrap();
    let legacy = workspace.path().join(DATABASE);
    let connection = Connection::open(&legacy).unwrap();
    connection
        .execute_batch(include_str!("../../migrations/001_settings.sql"))
        .unwrap();
    connection.pragma_update(None, "user_version", 1).unwrap();
    connection
        .execute("INSERT INTO settings VALUES ('backup-test','17')", [])
        .unwrap();
    connection.close().unwrap();
    let database = archive::hash_file(&legacy, DATABASE).unwrap();
    let contents = fs::read(&legacy).unwrap();
    let source = workspace.path().join("legacy.zip");
    let newer = fixture_manifest(999, database.clone());
    write_fixture_zip(&source, &newer, &[(DATABASE, &contents)]);
    assert!(backups
        .register(&source)
        .unwrap_err()
        .to_string()
        .contains("unsupported SQLite schema"));

    let mut invalid = fixture_manifest(1, database.clone());
    let mut bad_path = database.clone();
    bad_path.name = "../active-profile".into();
    invalid.files.push(bad_path);
    write_fixture_zip(
        &source,
        &invalid,
        &[(DATABASE, &contents), ("../active-profile", &contents)],
    );
    assert!(backups
        .register(&source)
        .unwrap_err()
        .to_string()
        .contains("unexpected file path"));

    let older = fixture_manifest(1, database);
    write_fixture_zip(&source, &older, &[(DATABASE, &contents)]);
    let good = backups.register(&source).unwrap();
    backups.stage_restore(&good.id, true).unwrap();
    storage.close().unwrap();
    backups.restore_on_startup().unwrap();
    let restored = Storage::open(root.path()).unwrap();
    assert_eq!(value(&restored), "17");
    assert_eq!(restored.schema_version().unwrap(), 6);
}

#[test]
fn rejects_duplicate_central_directory_entries_even_when_zip_reader_collapses_names() {
    let (_root, backups, _storage) = fixture();
    let original = backups.create_manual(&backups.backups).unwrap();
    let mut bytes = fs::read(&original.path).unwrap();
    // The generated archive is small and has a classic ZIP footer with no comment.
    let footer = bytes.len() - 22;
    assert_eq!(&bytes[footer..footer + 4], b"PK\x05\x06");
    let dir = u32::from_le_bytes(bytes[footer + 16..footer + 20].try_into().unwrap()) as usize;
    let entry_bytes = 46
        + [28, 30, 32]
            .iter()
            .map(|i| u16::from_le_bytes(bytes[dir + i..dir + i + 2].try_into().unwrap()) as usize)
            .sum::<usize>();
    let extra = bytes[dir..dir + entry_bytes].to_vec();
    let mut end = bytes.split_off(footer);
    let count = u16::from_le_bytes(end[8..10].try_into().unwrap()) + 1;
    end[8..10].copy_from_slice(&count.to_le_bytes());
    end[10..12].copy_from_slice(&count.to_le_bytes());
    let new_size = (footer - dir + entry_bytes) as u32;
    end[12..16].copy_from_slice(&new_size.to_le_bytes());
    bytes.extend(extra);
    bytes.extend(end);
    let external = tempfile::tempdir().unwrap();
    let file = external.path().join("duplicate.zip");
    fs::write(&file, bytes).unwrap();
    assert!(backups
        .register(&file)
        .unwrap_err()
        .to_string()
        .contains("duplicate"));
}

#[test]
fn failed_safety_backup_leaves_the_original_profile_active() {
    let (root, backups, storage) = fixture();
    set(&storage, "11");
    let previous = backups.active_profile().unwrap();
    let backup = backups.create_manual(&backups.backups).unwrap();
    backups.stage_restore(&backup.id, true).unwrap();
    storage.close().unwrap();
    let active = backups.profile_path(previous).unwrap();
    // The application refuses to omit an unexpected file from a safety archive.
    let unexpected = active.join("attachments").join("unmanaged-file");
    fs::write(&unexpected, b"preserve these bytes").unwrap();
    let error = backups.restore_on_startup().unwrap_err();
    assert!(format!("{error:#}").contains("could not be backed up safely"));
    assert_eq!(backups.active_profile().unwrap(), previous);
    assert_eq!(fs::read(unexpected).unwrap(), b"preserve these bytes");
    assert_eq!(value(&Storage::open(root.path()).unwrap()), "11");
}

#[cfg(target_os = "linux")]
#[test]
fn insufficient_free_space_preserves_the_active_profile_and_existing_backup() {
    let (_root, backups, storage) = fixture();
    set(&storage, "9");
    let existing = backups.create_manual(&backups.backups).unwrap();
    let free = fs2::available_space(&backups.backups).unwrap();
    // Use a sparse logical size to exercise real free-space accounting without consuming the disk.
    if !(8 * 1024 * 1024..63 * 1024 * 1024 * 1024).contains(&free) {
        return;
    }
    let original = backups.active_profile().unwrap();
    let attachment = backups
        .profile_path(original)
        .unwrap()
        .join("attachments")
        .join(Uuid::new_v4().to_string());
    File::create(&attachment)
        .unwrap()
        .set_len(free + 1)
        .unwrap();
    let error = backups.create_manual(&backups.backups).unwrap_err();
    assert!(error_message(&error).contains("not enough free space"));
    assert_eq!(backups.active_profile().unwrap(), original);
    assert_eq!(value(&storage), "9");
    assert_eq!(fs::metadata(attachment).unwrap().len(), free + 1);
    assert!(existing.path.exists());
    assert_eq!(backups.overview().unwrap().items.len(), 1);
    assert_eq!(fs::read_dir(&backups.work).unwrap().count(), 0);
}

#[test]
fn cancelling_a_stale_marker_cannot_remove_an_original_profile() {
    let (root, backups, storage) = fixture();
    let existing_profile = Uuid::new_v4();
    let directory = backups.profile_path(existing_profile).unwrap();
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("original-record"), b"original").unwrap();
    let manual = backups.create_manual(&backups.backups).unwrap();
    backups.stage_restore(&manual.id, true).unwrap();
    let mut marker: serde_json::Value = read_json(&backups.pending_path()).unwrap().unwrap();
    marker["staged"] = serde_json::Value::String(existing_profile.to_string());
    write_json(&backups.pending_path(), &marker).unwrap();
    backups.cancel_restore().unwrap();
    assert_eq!(
        fs::read(directory.join("original-record")).unwrap(),
        b"original"
    );
    assert!(!root.path().join("pending-restore.json").exists());
    storage.close().unwrap();
}

#[test]
fn disaster_restore_preserves_missing_or_corrupt_database_profiles() {
    for damage in [None, Some(b"damaged SQLite bytes".as_slice()), Some(b"")] {
        let (root, service, storage) = fixture();
        set(&storage, "11");
        let saved = service.create_manual(&service.backups).unwrap();
        let id = service.active_profile().unwrap();
        let profile = service.profile_path(id).unwrap();
        let attachment = profile.join("attachments").join(Uuid::new_v4().to_string());
        fs::write(&attachment, b"later attachment").unwrap();
        storage.close().unwrap();
        let original = profile.join(DATABASE);
        match damage {
            Some(bytes) => fs::write(&original, bytes).unwrap(),
            None => fs::remove_file(&original).unwrap(),
        }

        service.stage_restore(&saved.id, true).unwrap();
        let restarted = Backups::new(root.path()).unwrap();
        restarted.restore_on_startup().unwrap();
        assert_ne!(restarted.active_profile().unwrap(), id);
        assert_eq!(value(&Storage::open(root.path()).unwrap()), "11");
        assert_eq!(fs::read(&original).ok().as_deref(), damage);
        assert_eq!(fs::read(&attachment).unwrap(), b"later attachment");
        assert!(saved.path.exists());
        assert!(restarted
            .overview()
            .unwrap()
            .items
            .iter()
            .all(|item| item.kind != Kind::Safety));
        restarted.restore_on_startup().unwrap();
    }
}

#[test]
fn disaster_restore_recovers_missing_and_damaged_pointers_without_mutating_original_profiles() {
    for damage in [None, Some(b"broken pointer\xff".as_slice())] {
        let (root, service, storage) = fixture();
        set(&storage, "3");
        let saved = service.create_manual(&service.backups).unwrap();
        let original = service.active_profile().unwrap();
        let path = service.profile_path(original).unwrap().join(DATABASE);
        let pointer = root.path().join("active-profile");
        storage.close().unwrap();
        let original_bytes = fs::read(&path).unwrap();
        match damage {
            Some(bytes) => fs::write(&pointer, bytes).unwrap(),
            None => fs::remove_file(&pointer).unwrap(),
        }
        assert!(Storage::open(root.path()).is_err());

        service.stage_restore(&saved.id, true).unwrap();
        let staged: serde_json::Value = read_json(&service.pending_path()).unwrap().unwrap();
        let id = staged["staged"].as_str().unwrap();
        service.cancel_restore().unwrap();
        assert_eq!(fs::read(&pointer).ok().as_deref(), damage);
        assert!(!root.path().join("profiles").join(id).exists());

        service.stage_restore(&saved.id, true).unwrap();
        let staged: serde_json::Value = read_json(&service.pending_path()).unwrap().unwrap();
        let id = staged["staged"].as_str().unwrap();
        let restart = Backups::new(root.path()).unwrap();
        restart.restore_on_startup().unwrap();
        assert_eq!(restart.active_profile().unwrap().to_string(), id);
        assert_eq!(value(&Storage::open(root.path()).unwrap()), "3");
        assert_eq!(fs::read(path).unwrap(), original_bytes);
        assert_eq!(
            fs::read(root.path().join(format!("active-profile.recovery-{id}")))
                .ok()
                .as_deref(),
            damage
        );
    }
}

#[test]
fn failed_recovery_reinstates_damaged_pointer_and_can_be_retried() {
    let (root, service, storage) = fixture();
    set(&storage, "5");
    let saved = service.create_manual(&service.backups).unwrap();
    let original = service.active_profile().unwrap();
    let pointer = root.path().join("active-profile");
    storage.close().unwrap();
    fs::write(&pointer, b"preserve damaged pointer").unwrap();
    service.stage_restore(&saved.id, true).unwrap();
    let pending: serde_json::Value = read_json(&service.pending_path()).unwrap().unwrap();
    let staged = pending["staged"].as_str().unwrap();
    let staged_db = root.path().join("profiles").join(staged).join(DATABASE);

    // Interrupt after publication of the replacement pointer and then lose the staged database.
    atomic_file(&pointer, staged.as_bytes()).unwrap();
    fs::remove_file(staged_db).unwrap();
    let restart = Backups::new(root.path()).unwrap();
    assert!(restart.restore_on_startup().is_err());
    assert_eq!(fs::read(&pointer).unwrap(), b"preserve damaged pointer");
    assert!(saved.path.exists());
    assert!(restart
        .profile_path(original)
        .unwrap()
        .join(DATABASE)
        .is_file());
    assert!(Storage::open(root.path()).is_err());

    restart.stage_restore(&saved.id, true).unwrap();
    Backups::new(root.path())
        .unwrap()
        .restore_on_startup()
        .unwrap();
    assert_eq!(value(&Storage::open(root.path()).unwrap()), "5");
}

#[test]
fn damaged_catalog_rebuilds_only_verified_archives_and_pauses_automatic_cleanup() {
    let (root, service, storage) = fixture();
    set(&storage, "8");
    let external = tempfile::tempdir().unwrap();
    let manual = service.create_manual(external.path()).unwrap();
    let valid: Vec<_> = (0..8)
        .map(|day| {
            service
                .create(
                    Kind::Automatic,
                    &service.backups,
                    now() + TimeDelta::days(day),
                )
                .unwrap()
        })
        .collect();
    let partial_id = Uuid::new_v4().to_string();
    let partial = service
        .backups
        .join(format!("NoteHelena-automatic-partial-{partial_id}.zip"));
    let bytes = fs::read(&valid[0].path).unwrap();
    fs::write(&partial, &bytes[..bytes.len() / 2]).unwrap();

    let bad_id = Uuid::new_v4().to_string();
    let bad = service
        .backups
        .join(format!("NoteHelena-manual-invalid-{bad_id}.zip"));
    let blob = service.work.join("invalid.sqlite3");
    fs::write(&blob, b"not a sqlite database").unwrap();
    let mut manifest = fixture_manifest(5, archive::hash_file(&blob, DATABASE).unwrap());
    manifest.id = bad_id;
    write_fixture_zip(&bad, &manifest, &[(DATABASE, b"not a sqlite database")]);

    let damaged = b"{ a truncated catalog";
    fs::write(service.catalog_path(), damaged).unwrap();
    let rebuilt = service.overview().unwrap();
    assert!(rebuilt.catalog_recovery);
    assert_eq!(rebuilt.items.len(), valid.len());
    assert!(rebuilt
        .items
        .iter()
        .all(|item| item.verification == Verification::Verified));
    assert_eq!(service.catalog().unwrap().len(), valid.len());
    let quarantine: Vec<_> = fs::read_dir(&service.backups)
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("catalog.quarantine-")
        })
        .collect();
    assert_eq!(quarantine.len(), 1);
    assert_eq!(fs::read(quarantine[0].path()).unwrap(), damaged);
    assert!(partial.exists() && bad.exists() && manual.path.exists());

    let restart = Backups::new(root.path()).unwrap();
    assert!(restart.overview().unwrap().catalog_recovery);
    let created = restart
        .run_automatic(now() + TimeDelta::days(8))
        .unwrap()
        .unwrap();
    assert!(created.path.exists());
    assert!(valid.iter().all(|item| item.path.exists()));
    assert_eq!(restart.overview().unwrap().items.len(), 9);
    assert!(restart.stage_restore(&partial_id, true).is_err());
    assert!(!restart.pending_path().exists());

    restart.register(&manual.path).unwrap();
    assert_eq!(restart.overview().unwrap().items.len(), 10);
    assert_eq!(restart.cleanup().unwrap(), 2);
    assert!(!restart.overview().unwrap().catalog_recovery);
    assert!(partial.exists() && bad.exists() && manual.path.exists());
    assert_eq!(value(&storage), "8");
}

#[cfg(windows)]
#[test]
fn exclusive_windows_database_lock_blocks_activation_until_retried() {
    use std::os::windows::fs::OpenOptionsExt;
    let (root, service, storage) = fixture();
    set(&storage, "9");
    let archive = service.create_manual(&service.backups).unwrap();
    service.stage_restore(&archive.id, true).unwrap();
    storage.close().unwrap();
    let original = service.active_profile().unwrap();
    let database = service.profile_path(original).unwrap().join(DATABASE);
    let lock = File::options()
        .read(true)
        .share_mode(0)
        .open(database)
        .unwrap();
    assert!(service.restore_on_startup().is_err());
    assert_eq!(service.active_profile().unwrap(), original);
    assert!(archive.path.exists());
    drop(lock);
    service.stage_restore(&archive.id, true).unwrap();
    service.restore_on_startup().unwrap();
    assert_eq!(value(&Storage::open(root.path()).unwrap()), "9");
}

#[cfg(unix)]
#[test]
fn inaccessible_database_is_preserved_and_does_not_bypass_safety_backup() {
    use std::os::unix::fs::PermissionsExt;
    let (root, service, storage) = fixture();
    set(&storage, "7");
    let archive = service.create_manual(&service.backups).unwrap();
    service.stage_restore(&archive.id, true).unwrap();
    let original = service.active_profile().unwrap();
    let database = service.profile_path(original).unwrap().join(DATABASE);
    storage.close().unwrap();
    let permissions = fs::metadata(&database).unwrap().permissions();
    fs::set_permissions(&database, fs::Permissions::from_mode(0)).unwrap();
    if File::open(&database).is_ok() {
        fs::set_permissions(&database, permissions).unwrap();
        return; // A privileged test user can bypass file permissions.
    }

    let error = service.restore_on_startup().unwrap_err();
    fs::set_permissions(&database, permissions).unwrap();
    assert!(format!("{error:#}").contains("could not be checked safely"));
    assert_eq!(service.active_profile().unwrap(), original);
    assert_eq!(value(&Storage::open(root.path()).unwrap()), "7");
    assert!(archive.path.exists());
    service.stage_restore(&archive.id, true).unwrap();
    service.restore_on_startup().unwrap();
}

#[test]
fn malformed_pending_record_is_quarantined_without_switching_profiles() {
    let (root, service, storage) = fixture();
    set(&storage, "6");
    let archive = service.create_manual(&service.backups).unwrap();
    let original = service.active_profile().unwrap();
    service.stage_restore(&archive.id, true).unwrap();
    fs::write(service.pending_path(), b"truncated").unwrap();
    storage.close().unwrap();
    assert!(service.restore_on_startup().is_err());
    assert!(!service.pending_path().exists());
    assert_eq!(service.active_profile().unwrap(), original);
    assert_eq!(value(&Storage::open(root.path()).unwrap()), "6");
    assert!(fs::read_dir(root.path()).unwrap().flatten().any(|item| {
        item.file_name()
            .to_string_lossy()
            .starts_with("pending-restore.quarantine-")
    }));
    service.stage_restore(&archive.id, true).unwrap();
    service.restore_on_startup().unwrap();
}

#[test]
fn cancellation_preserves_changed_stages_and_the_only_recoverable_copy() {
    for archive_missing in [false, true] {
        let (root, backups, storage) = fixture();
        set(&storage, "16");
        let archive = backups.create_manual(&backups.backups).unwrap();
        backups.stage_restore(&archive.id, true).unwrap();
        let pending: serde_json::Value = read_json(&backups.pending_path()).unwrap().unwrap();
        let staged = root
            .path()
            .join("profiles")
            .join(pending["staged"].as_str().unwrap());
        if archive_missing {
            fs::remove_file(&archive.path).unwrap();
        } else {
            fs::write(
                staged.join("staging").join("manual-notes"),
                b"preserve this file",
            )
            .unwrap();
        }
        backups.cancel_restore().unwrap();
        assert_eq!(backups.overview().unwrap().retained_stages, 1);
        assert!(!backups.restore_requested());
        backups.restore_on_startup().unwrap();
        assert!(staged.join(DATABASE).is_file());
        assert_eq!(value(&storage), "16");
        if !archive_missing {
            assert!(archive.path.is_file());
            assert_eq!(
                fs::read(staged.join("staging/manual-notes")).unwrap(),
                b"preserve this file"
            );
        }
    }
}

#[test]
fn verification_timestamps_describe_actual_checks_and_match_legacy_receipts() {
    let (_root, backups, _storage) = fixture();
    let archive = backups.run_automatic(now()).unwrap().unwrap();
    let mut data = serde_json::to_value(backups.catalog().unwrap()).unwrap();
    data[&archive.id]
        .as_object_mut()
        .unwrap()
        .remove("verified_at");
    write_json(&backups.catalog_path(), &data).unwrap();
    let legacy = backups.overview().unwrap().items.remove(0);
    assert_eq!(legacy.verification, Verification::Verified);
    assert!(legacy.verified_at.is_none());

    let before = Utc::now().timestamp_millis();
    let checked = backups.verify(&archive.id).unwrap();
    assert!(checked
        .verified_at
        .is_some_and(|date| date >= before && date <= Utc::now().timestamp_millis()));
    assert_eq!(
        backups.overview().unwrap().items[0].verified_at,
        checked.verified_at
    );
    File::options()
        .append(true)
        .open(&archive.path)
        .unwrap()
        .write_all(b"extra bytes")
        .unwrap();
    let changed = backups.overview().unwrap().items.remove(0);
    assert_eq!(changed.verification, Verification::NeedsVerification);
    assert_eq!(changed.verified_at, checked.verified_at);
}
