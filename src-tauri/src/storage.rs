use anyhow::{bail, ensure};
use rusqlite::{
    backup::{Backup, StepResult},
    config::DbConfig,
    Connection, OpenFlags, TransactionBehavior,
};
use std::{
    error::Error,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_settings.sql"),
    include_str!("../migrations/002_calendar_events.sql"),
    include_str!("../migrations/003_goals.sql"),
    include_str!("../migrations/004_goals_habits.sql"),
    include_str!("../migrations/005_activity_search.sql"),
    include_str!("../migrations/006_product_lifecycle.sql"),
];

type StorageResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

pub struct Storage {
    pub(crate) connection: Connection,
    pub(crate) exports: PathBuf,
}

impl Storage {
    pub fn open(root: &Path) -> StorageResult<Self> {
        ensure_directory(root)?;
        for directory in ["backups", "exports", "profiles"] {
            ensure_directory(&root.join(directory))?;
        }

        let pointer = root.join("active-profile");
        match read_active_profile(root) {
            Ok(id) => Self::open_profile(root, id, false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if has_profiles(root)? {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "The active profile pointer is missing. Use Settings to recover a backup.",
                    )
                    .into());
                }
                let id = Uuid::new_v4();
                let storage = Self::open_profile(root, id, true)?;
                let mut file = tempfile::NamedTempFile::new_in(root)?;
                writeln!(file, "{id}")?;
                file.as_file().sync_all()?;
                match file.persist_noclobber(&pointer) {
                    Ok(_) => Ok(storage),
                    Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                        storage.close()?;
                        let id = read_active_profile(root)?;
                        Self::open_profile(root, id, false)
                    }
                    Err(error) => Err(error.into()),
                }
            }
            Err(error) => Err(error.into()),
        }
    }

    pub(crate) fn open_profile(root: &Path, id: Uuid, create: bool) -> StorageResult<Self> {
        reject_link(root)?;
        let profiles = root.join("profiles");
        reject_link(&profiles)?;
        let profile = profiles.join(id.to_string());
        reject_link(&profile)?;
        if create {
            fs::create_dir(&profile)?;
        }

        for filename in [
            "notehelena.sqlite3",
            "notehelena.sqlite3-wal",
            "notehelena.sqlite3-shm",
            "notehelena.sqlite3-journal",
        ] {
            reject_link(&profile.join(filename))?;
        }
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        if create {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let mut connection =
            Connection::open_with_flags(profile.join("notehelena.sqlite3"), flags)?;
        ensure_directory(&profile.join("attachments"))?;
        ensure_directory(&profile.join("staging"))?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        connection.set_prepared_statement_cache_capacity(32);
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;",
        )?;
        migrate(&mut connection, &root.join("backups"))?;
        Ok(Self {
            connection,
            exports: root.join("exports"),
        })
    }

    pub fn schema_version(&self) -> rusqlite::Result<usize> {
        self.connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
    }

    pub fn close(self) -> rusqlite::Result<()> {
        self.connection.close().map_err(|(_, error)| error)
    }
}

fn has_profiles(root: &Path) -> io::Result<bool> {
    let profiles = root.join("profiles");
    reject_link(&profiles)?;
    match fs::read_dir(profiles) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry?;
                if entry.file_name().to_str().is_some_and(|name| {
                    Uuid::parse_str(name).is_ok_and(|id| id.to_string() == name)
                }) {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub fn windows_data_root(local_data: &Path, legacy: &Path) -> PathBuf {
    // The per-user installer owns the directory above this one. The legacy
    // root retains its catalog paths and remains usable on existing installs.
    let preferred = local_data.join("NoteHelena").join("data");
    let path_present = |path: &Path| !matches!(fs::symlink_metadata(path), Err(error) if error.kind() == io::ErrorKind::NotFound);
    let legacy_has_data = ["active-profile", "profiles", "backups"]
        .iter()
        .any(|name| path_present(&legacy.join(name)));
    if !path_present(&preferred.join("active-profile"))
        && matches!(has_profiles(&preferred), Ok(false))
        && legacy_has_data
    {
        return legacy.to_path_buf();
    }
    preferred
}

pub(crate) fn read_active_profile(root: &Path) -> io::Result<Uuid> {
    let path = root.join("active-profile");
    reject_link(root)?;
    reject_link(&path)?;
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The active profile pointer is not a regular file",
        ));
    }
    let mut id = String::new();
    fs::File::open(path)?.take(65).read_to_string(&mut id)?;
    if id.len() > 64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The active profile pointer is too large",
        ));
    }
    Uuid::parse_str(id.trim()).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub(crate) fn ensure_directory(path: &Path) -> io::Result<()> {
    reject_link(path)?;
    fs::create_dir_all(path)
}

pub(crate) fn reject_link(path: &Path) -> io::Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let is_link = metadata.file_type().is_symlink();
    #[cfg(windows)]
    let is_link = {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        is_link || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    };
    if is_link {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Managed storage paths cannot be links",
        ));
    }
    Ok(())
}

fn migrate(connection: &mut Connection, backups: &Path) -> StorageResult<()> {
    let current: usize = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > MIGRATIONS.len() {
        return Err(format!("Unsupported newer SQLite schema version {current}").into());
    }
    if current == MIGRATIONS.len() {
        return Ok(());
    }
    if current > 0 {
        // The released schemas contain no attachment references. A later
        // schema with attachment references needs a full profile backup.
        if current > 5 {
            return Err(
                "A verified profile backup is required before upgrading this schema".into(),
            );
        }
        backup_before_migration(connection, backups, current)?;
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let locked_version: usize =
        transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if locked_version != current {
        return Err("The schema changed during startup. Restart NoteHelena.".into());
    }
    apply_migrations(&transaction, current, MIGRATIONS.len())?;
    transaction.commit()?;
    Ok(())
}

fn apply_migrations(connection: &Connection, current: usize, target: usize) -> anyhow::Result<()> {
    for (index, sql) in MIGRATIONS.iter().take(target).enumerate().skip(current) {
        let version = index + 1;
        connection
            .execute_batch(sql)
            .and_then(|_| connection.pragma_update(None, "user_version", version))
            .map_err(|error| anyhow::anyhow!("SQLite migration {version} failed: {error}"))?;
    }
    Ok(())
}

pub(crate) fn copy_snapshot(
    source: &Connection,
    destination: &mut Connection,
) -> anyhow::Result<()> {
    let started = std::time::Instant::now();
    {
        let backup = Backup::new(source, destination)?;
        loop {
            match backup.step(256)? {
                StepResult::Done => break,
                StepResult::More => {}
                _ if started.elapsed() < Duration::from_secs(5) => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                _ => bail!("The database is busy. Try again after the other operation finishes."),
            }
        }
    }
    destination.pragma_update(None, "journal_mode", "DELETE")?;
    Ok(())
}

fn check_integrity(connection: &Connection, version: usize) -> anyhow::Result<()> {
    let integrity: String =
        connection.pragma_query_value(None, "integrity_check", |row| row.get(0))?;
    let actual: usize = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    ensure!(
        integrity == "ok" && actual == version,
        "The SQLite database failed integrity or schema verification."
    );
    ensure!(
        !connection.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "The SQLite database contains broken references."
    );
    Ok(())
}

pub(crate) fn supported_schema(version: usize) -> bool {
    (1..=MIGRATIONS.len()).contains(&version)
}

fn schema(
    connection: &Connection,
) -> rusqlite::Result<Vec<(String, String, String, Option<String>)>> {
    let mut query = connection.prepare("SELECT type,name,tbl_name,sql FROM sqlite_schema WHERE name <> 'sqlite_sequence' ORDER BY type,name")?;
    let rows = query.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })?;
    rows.collect()
}

fn matches_schema(connection: &Connection, version: usize) -> anyhow::Result<bool> {
    ensure!(
        supported_schema(version),
        "This database uses an unsupported SQLite schema version."
    );
    let expected = Connection::open_in_memory()?;
    expected.pragma_update(None, "foreign_keys", "ON")?;
    apply_migrations(&expected, 0, version)?;
    Ok(schema(connection)? == schema(&expected)?)
}

pub(crate) fn verify_snapshot(connection: &Connection, version: usize) -> anyhow::Result<()> {
    ensure!(
        matches_schema(connection, version)?,
        "The SQLite schema does not match NoteHelena."
    );
    check_integrity(connection, version)
}

pub(crate) fn active_database_is_consistent(connection: &Connection) -> anyhow::Result<bool> {
    let version = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let integrity: String =
        connection.pragma_query_value(None, "integrity_check", |row| row.get(0))?;
    Ok(integrity == "ok"
        && matches_schema(connection, version)?
        && !connection.prepare("PRAGMA foreign_key_check")?.exists([])?)
}

pub(crate) fn prepare_restored_database(
    path: &Path,
    source_version: usize,
) -> anyhow::Result<usize> {
    let mut connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    verify_snapshot(&connection, source_version)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    let transaction = connection.transaction()?;
    apply_migrations(&transaction, source_version, MIGRATIONS.len())?;
    transaction.execute(
        "INSERT INTO activity_fts(activity_fts,rank) VALUES ('integrity-check',1)",
        [],
    )?;
    check_integrity(&transaction, MIGRATIONS.len())?;
    transaction.commit()?;
    connection.pragma_update(None, "journal_mode", "DELETE")?;
    connection.close().map_err(|(_, error)| error)?;
    fs::OpenOptions::new().write(true).open(path)?.sync_all()?;
    Ok(MIGRATIONS.len())
}

fn backup_before_migration(
    source: &Connection,
    backups: &Path,
    source_version: usize,
) -> StorageResult<()> {
    let file = tempfile::NamedTempFile::new_in(backups)?;
    let mut destination =
        Connection::open_with_flags(file.path(), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    copy_snapshot(source, &mut destination)?;
    check_integrity(&destination, source_version)?;
    destination.close().map_err(|(_, error)| error)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(backups.join(format!(
        "pre-schema-{}-{}.sqlite3",
        source_version + 1,
        Uuid::new_v4()
    )))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_install_paths_keep_legacy_profiles_and_prefer_an_initialized_current_location() {
        let root = tempfile::tempdir().unwrap();
        let legacy = root.path().join("com.notehelena.desktop");
        let preferred = root.path().join("NoteHelena").join("data");
        fs::create_dir_all(legacy.join("logs")).unwrap();
        assert_eq!(windows_data_root(root.path(), &legacy), preferred);
        let old = Storage::open(&legacy).unwrap();
        let old_profile = read_active_profile(&legacy).unwrap();
        assert_eq!(windows_data_root(root.path(), &legacy), legacy);
        fs::create_dir_all(&preferred).unwrap();
        assert_eq!(windows_data_root(root.path(), &legacy), legacy);
        let new = Storage::open(&preferred).unwrap();
        assert_eq!(windows_data_root(root.path(), &legacy), preferred);
        assert_eq!(read_active_profile(&legacy).unwrap(), old_profile);
        old.close().unwrap();
        new.close().unwrap();
    }

    #[test]
    fn rejects_an_oversized_active_pointer_without_replacing_it() {
        let root = tempfile::tempdir().unwrap();
        let storage = Storage::open(root.path()).unwrap();
        storage.close().unwrap();
        let pointer = root.path().join("active-profile");
        let data = vec![b'a'; 128];
        fs::write(&pointer, &data).unwrap();
        assert!(Storage::open(root.path()).is_err());
        assert_eq!(fs::read(pointer).unwrap(), data);
    }

    #[test]
    fn a_killed_writer_recovers_committed_wal_and_rolls_back_the_open_transaction() {
        let root = tempfile::tempdir().unwrap();
        Storage::open(root.path()).unwrap().close().unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "storage::tests::crash_fixture_child",
            ])
            .env("NOTEHELENA_CRASH_FIXTURE", root.path())
            .spawn()
            .unwrap();
        let until = std::time::Instant::now() + Duration::from_secs(15);
        while !root.path().join("fixture-ready").exists() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(25));
        }
        let reached_transaction = root.path().join("fixture-ready").exists();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(
            reached_transaction,
            "The writer never reached the open transaction"
        );
        let recovered = Storage::open(root.path()).unwrap();
        let mut values = recovered
            .connection
            .prepare("SELECT key,value_json FROM settings ORDER BY key")
            .unwrap();
        let rows = values
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(rows, [("committed".into(), "42".into())]);
        check_integrity(&recovered.connection, MIGRATIONS.len()).unwrap();
    }

    #[test]
    #[ignore = "launched and killed by the WAL recovery test"]
    fn crash_fixture_child() {
        let Some(root) = std::env::var_os("NOTEHELENA_CRASH_FIXTURE") else {
            return;
        };
        let root = PathBuf::from(root);
        let storage = Storage::open(&root).unwrap();
        storage
            .connection
            .execute_batch(
                "INSERT INTO settings VALUES ('committed','42');
             BEGIN IMMEDIATE;
             UPDATE settings SET value_json='99' WHERE key='committed';
             INSERT INTO settings VALUES ('uncommitted','1');",
            )
            .unwrap();
        fs::write(root.join("fixture-ready"), b"ready").unwrap();
        std::thread::sleep(Duration::from_secs(20));
    }

    #[test]
    fn initializes_profile_directories_and_sqlite() {
        let root = tempfile::tempdir().unwrap();
        let storage = Storage::open(root.path()).unwrap();
        let id = fs::read_to_string(root.path().join("active-profile")).unwrap();
        let profile = root.path().join("profiles").join(id.trim());
        assert!(profile.join("attachments").is_dir());
        assert!(profile.join("staging").is_dir());
        assert!(root.path().join("backups").is_dir());
        assert!(root.path().join("exports").is_dir());
        assert!(profile.join("notehelena.sqlite3").is_file());
        assert_eq!(storage.schema_version().unwrap(), 6);
        for (pragma, expected) in [("foreign_keys", 1), ("synchronous", 2)] {
            let value: i32 = storage
                .connection
                .pragma_query_value(None, pragma, |row| row.get(0))
                .unwrap();
            assert_eq!(value, expected);
        }
        assert!(storage
            .connection
            .db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE)
            .unwrap());
        let journal: String = storage
            .connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap();
        assert_eq!(journal, "wal");
        storage
            .connection
            .execute("CREATE VIRTUAL TABLE temp.fts_check USING fts5(body)", [])
            .unwrap();
    }

    #[test]
    fn committed_data_survives_closing_and_reopening_storage() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let transaction = storage.connection.transaction().unwrap();
        transaction
            .execute("INSERT INTO settings VALUES (?1, ?2)", ["test", "42"])
            .unwrap();
        transaction.commit().unwrap();
        storage.close().unwrap();

        let reopened = Storage::open(root.path()).unwrap();
        let data: String = reopened
            .connection
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                ["test"],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(data, "42");
        assert_eq!(reopened.schema_version().unwrap(), 6);
    }

    #[test]
    fn v1_profile_is_backed_up_before_upgrade() {
        let root = tempfile::tempdir().unwrap();
        let id = Uuid::new_v4().to_string();
        let profile = root.path().join("profiles").join(&id);
        fs::create_dir_all(&profile).unwrap();
        fs::write(root.path().join("active-profile"), id).unwrap();
        let database = profile.join("notehelena.sqlite3");
        let old = Connection::open(&database).unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.pragma_update(None, "user_version", 1).unwrap();
        old.execute(
            "INSERT INTO settings VALUES (?1, ?2)",
            ["theme", r#""dark""#],
        )
        .unwrap();
        drop(old);

        let storage = Storage::open(root.path()).unwrap();
        assert_eq!(storage.schema_version().unwrap(), 6);
        let backups = root.path().join("backups");
        let backup = fs::read_dir(&backups)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let old = Connection::open_with_flags(backup, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        assert_eq!(
            old.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            1
        );
        for connection in [&old, &storage.connection] {
            let value = connection
                .query_row(
                    "SELECT value_json FROM settings WHERE key = 'theme'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap();
            assert_eq!(value, r#""dark""#);
        }
        storage.close().unwrap();
        Storage::open(root.path()).unwrap().close().unwrap();
        assert_eq!(fs::read_dir(backups).unwrap().count(), 1);
    }

    #[test]
    fn v2_profile_preserves_journal_records_and_backs_up_before_goal_migration() {
        let root = tempfile::tempdir().unwrap();
        let id = Uuid::new_v4().to_string();
        let profile = root.path().join("profiles").join(&id);
        fs::create_dir_all(&profile).unwrap();
        fs::write(root.path().join("active-profile"), id).unwrap();
        let old = Connection::open(profile.join("notehelena.sqlite3")).unwrap();
        for sql in &MIGRATIONS[..2] {
            old.execute_batch(sql).unwrap();
        }
        old.pragma_update(None, "user_version", 2).unwrap();
        old.execute("INSERT INTO calendar_events (id, title, description, activity_date, category, completed, start_date, end_date, created_at, updated_at)
            VALUES ('fixture', 'Previous entry', '', '2024-02-29', '', 1, '2024-02-29', '2024-03-01', 1, 1)", []).unwrap();
        drop(old);
        let storage = Storage::open(root.path()).unwrap();
        assert_eq!(storage.schema_version().unwrap(), 6);
        assert_eq!(
            storage
                .list_activities("2024-02-29", "2024-03-01")
                .unwrap()
                .len(),
            1
        );
        assert!(storage.list_goals().unwrap().is_empty());
        let backup = fs::read_dir(root.path().join("backups"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert!(backup
            .file_name()
            .to_string_lossy()
            .starts_with("pre-schema-3-"));
        let connection =
            Connection::open_with_flags(backup.path(), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let title: String = connection
            .query_row("SELECT title FROM calendar_events", [], |row| row.get(0))
            .unwrap();
        assert_eq!(title, "Previous entry");
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            2
        );
    }

    #[test]
    fn v3_preserves_completed_goals_and_milestones() {
        let root = tempfile::tempdir().unwrap();
        let id = Uuid::new_v4().to_string();
        let profile = root.path().join("profiles").join(&id);
        fs::create_dir_all(&profile).unwrap();
        fs::write(root.path().join("active-profile"), id).unwrap();
        let old = Connection::open(profile.join("notehelena.sqlite3")).unwrap();
        for sql in &MIGRATIONS[..3] {
            old.execute_batch(sql).unwrap();
        }
        old.pragma_update(None, "user_version", 3).unwrap();
        let goal = Uuid::new_v4().to_string();
        old.execute("INSERT INTO goals VALUES (?1,'Legacy','Notes','completed','2025-06-01',1735689600000,1735776000000)", [&goal]).unwrap();
        old.execute(
            "INSERT INTO goal_milestones VALUES ('m',?1,'Step',0,1735776000000)",
            [&goal],
        )
        .unwrap();
        drop(old);
        let storage = Storage::open(root.path()).unwrap();
        let goals = storage.list_goals().unwrap();
        assert_eq!(storage.schema_version().unwrap(), 6);
        assert!(goals[0].completed && goals[0].milestones[0].completed);
        assert_eq!(goals[0].progress, 100);
        assert_eq!(storage.goal_achievements(&goal).unwrap(), [1735776000000]);
        assert!(fs::read_dir(root.path().join("backups"))
            .unwrap()
            .any(|entry| entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("pre-schema-4-")));
        assert!(!storage
            .connection
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap());
    }

    #[test]
    fn v5_preserves_goal_achievements_and_correction_of_off_schedule_logs() {
        use crate::habits::LogStatus;
        let root = tempfile::tempdir().unwrap();
        let id = Uuid::new_v4().to_string();
        let profile = root.path().join("profiles").join(&id);
        fs::create_dir_all(&profile).unwrap();
        fs::write(root.path().join("active-profile"), id).unwrap();
        let old = Connection::open(profile.join("notehelena.sqlite3")).unwrap();
        for sql in &MIGRATIONS[..5] {
            old.execute_batch(sql).unwrap();
        }
        old.pragma_update(None, "user_version", 5).unwrap();
        let goal = Uuid::new_v4().to_string();
        let habit = Uuid::new_v4().to_string();
        old.execute(
            "INSERT INTO goals VALUES (?1,'Goal','','','completed',100,'2024-01-01',NULL,1,1)",
            [&goal],
        )
        .unwrap();
        old.execute(
            "INSERT INTO goal_achievements VALUES (19,?1,1704153600000)",
            [&goal],
        )
        .unwrap();
        old.execute(
            "INSERT INTO habits VALUES (?1,'Habit','','','2024-01-01')",
            [&habit],
        )
        .unwrap();
        old.execute("INSERT INTO habit_schedule_revisions VALUES (?1,'2024-01-01','daily',127,0), (?1,'2024-01-02','daily',127,1)", [&habit]).unwrap();
        old.execute("INSERT INTO habit_completions VALUES (?1,'2024-01-01','completed'), (?1,'2024-01-02','completed')", [&habit]).unwrap();
        drop(old);

        let mut storage = Storage::open(root.path()).unwrap();
        assert!(fs::read_dir(root.path().join("backups"))
            .unwrap()
            .any(|entry| entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("pre-schema-6-")));
        storage.delete_goal(&goal).unwrap();
        assert_eq!(storage.goal_achievements(&goal).unwrap(), [1704153600000]);
        storage
            .set_habit_log(&habit, "2024-01-02", "2024-01-03", None)
            .unwrap();
        storage
            .set_habit_log(&habit, "2024-01-02", "2024-01-03", Some(LogStatus::Missed))
            .unwrap();
        assert!(storage
            .set_habit_log(
                &habit,
                "2024-01-03",
                "2024-01-03",
                Some(LogStatus::Completed)
            )
            .is_err());
        storage.close().unwrap();

        let storage = Storage::open(root.path()).unwrap();
        assert_eq!(storage.goal_achievements(&goal).unwrap(), [1704153600000]);
        let mut logs = storage
            .connection
            .prepare("SELECT local_date,status FROM habit_completions ORDER BY local_date")
            .unwrap();
        let states = logs
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            states,
            [
                ("2024-01-01".into(), "completed".into()),
                ("2024-01-02".into(), "missed".into())
            ]
        );
        verify_snapshot(&storage.connection, 6).unwrap();
    }

    #[test]
    fn refuses_to_replace_a_missing_active_database() {
        let root = tempfile::tempdir().unwrap();
        let storage = Storage::open(root.path()).unwrap();
        storage.close().unwrap();
        let id = fs::read_to_string(root.path().join("active-profile")).unwrap();
        let database = root
            .path()
            .join("profiles")
            .join(id.trim())
            .join("notehelena.sqlite3");
        fs::remove_file(&database).unwrap();
        assert!(Storage::open(root.path()).is_err());
        assert!(!database.exists());
    }

    #[test]
    fn refuses_newer_schema_and_preserves_its_version() {
        let root = tempfile::tempdir().unwrap();
        let storage = Storage::open(root.path()).unwrap();
        storage
            .connection
            .pragma_update(None, "user_version", 99)
            .unwrap();
        storage.close().unwrap();
        let error = Storage::open(root.path())
            .err()
            .expect("must reject newer schema");
        assert!(error.to_string().contains("version 99"));
        let id = fs::read_to_string(root.path().join("active-profile")).unwrap();
        let connection = Connection::open(
            root.path()
                .join("profiles")
                .join(id.trim())
                .join("notehelena.sqlite3"),
        )
        .unwrap();
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            99
        );
    }
}
