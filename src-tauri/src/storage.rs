use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::{
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
    time::Duration,
};
use uuid::Uuid;

const MIGRATIONS: &[&str] = &[include_str!("../migrations/001_settings.sql")];

type StorageResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

pub struct Storage {
    connection: Connection,
}

impl Storage {
    pub fn open(root: &Path) -> StorageResult<Self> {
        ensure_directory(root)?;
        for directory in ["backups", "exports", "profiles"] {
            ensure_directory(&root.join(directory))?;
        }

        let pointer = root.join("active-profile");
        reject_link(&pointer)?;
        match fs::read_to_string(&pointer) {
            Ok(id) => Self::open_profile(root, Uuid::parse_str(id.trim())?, false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let id = Uuid::new_v4();
                let storage = Self::open_profile(root, id, true)?;
                let mut file = tempfile::NamedTempFile::new_in(root)?;
                writeln!(file, "{id}")?;
                file.as_file().sync_all()?;
                match file.persist_noclobber(&pointer) {
                    Ok(_) => Ok(storage),
                    Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                        storage.close()?;
                        reject_link(&pointer)?;
                        let id = Uuid::parse_str(fs::read_to_string(pointer)?.trim())?;
                        Self::open_profile(root, id, false)
                    }
                    Err(error) => Err(error.into()),
                }
            }
            Err(error) => Err(error.into()),
        }
    }

    fn open_profile(root: &Path, id: Uuid, create: bool) -> StorageResult<Self> {
        let profile = root.join("profiles").join(id.to_string());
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
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
        if create {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let mut connection =
            Connection::open_with_flags(profile.join("notehelena.sqlite3"), flags)?;
        ensure_directory(&profile.join("attachments"))?;
        ensure_directory(&profile.join("staging"))?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;",
        )?;
        migrate(&mut connection)?;
        Ok(Self { connection })
    }

    pub fn schema_version(&self) -> rusqlite::Result<usize> {
        self.connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
    }

    pub fn close(self) -> rusqlite::Result<()> {
        self.connection.close().map_err(|(_, error)| error)
    }
}

fn ensure_directory(path: &Path) -> io::Result<()> {
    reject_link(path)?;
    fs::create_dir_all(path)
}

fn reject_link(path: &Path) -> io::Result<()> {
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

fn migrate(connection: &mut Connection) -> StorageResult<()> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current: usize = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > MIGRATIONS.len() {
        return Err(format!("Unsupported newer SQLite schema version {current}").into());
    }
    // Existing released profiles require a verified recovery backup before any future upgrade.
    if current > 0 && current < MIGRATIONS.len() {
        return Err("A verified recovery backup is required before upgrading this profile".into());
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        let version = index + 1;
        transaction
            .execute_batch(sql)
            .and_then(|_| transaction.pragma_update(None, "user_version", version))
            .map_err(|error| format!("SQLite migration {version} failed: {error}"))?;
    }
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(storage.schema_version().unwrap(), 1);
        for (pragma, expected) in [("foreign_keys", 1), ("synchronous", 2)] {
            let value: i32 = storage
                .connection
                .pragma_query_value(None, pragma, |row| row.get(0))
                .unwrap();
            assert_eq!(value, expected);
        }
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
        assert_eq!(reopened.schema_version().unwrap(), 1);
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
