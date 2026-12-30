use crate::{journal::JournalError, storage::Storage};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct Tag {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
pub struct TagInput {
    pub id: String,
    pub name: String,
}

pub(super) fn tag_id(value: &str) -> Result<String, JournalError> {
    Uuid::parse_str(value)
        .map(|id| id.to_string())
        .map_err(|_| JournalError::Invalid("Invalid tag ID."))
}

pub(super) fn read_tag(row: &Row<'_>) -> rusqlite::Result<Tag> {
    Ok(Tag {
        id: row.get(0)?,
        name: row.get(1)?,
    })
}

pub(super) fn list(connection: &Connection) -> rusqlite::Result<Vec<Tag>> {
    let mut query = connection.prepare_cached("SELECT id,name FROM tags ORDER BY name_key,id")?;
    let rows = query.query_map([], read_tag)?;
    rows.collect()
}

impl Storage {
    pub fn save_tag(&mut self, input: TagInput, create: bool) -> Result<(), JournalError> {
        let id = tag_id(&input.id)?;
        let name = input.name.trim();
        if !(1..=64).contains(&name.chars().count()) || name.chars().any(char::is_control) {
            return Err(JournalError::Invalid(
                "Use a tag name of 1–64 characters without control characters.",
            ));
        }
        let key = name.to_lowercase();
        let transaction = self.connection.transaction()?;
        let existing = transaction
            .query_row("SELECT id FROM tags WHERE name_key=?1", [&key], |row| {
                row.get::<_, String>(0)
            })
            .optional()?;
        if existing.is_some_and(|other| other != id) {
            return Err(JournalError::Invalid(
                "A tag with this name already exists.",
            ));
        }
        if create {
            transaction.execute(
                "INSERT INTO tags (id,name,name_key) VALUES (?1,?2,?3) ON CONFLICT(id) DO NOTHING",
                params![id, name, key],
            )?;
        } else if transaction.execute(
            "UPDATE tags SET name=?2,name_key=?3 WHERE id=?1",
            params![id, name, key],
        )? == 0
        {
            return Err(JournalError::Invalid("This tag no longer exists."));
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn delete_tag(&mut self, id: &str) -> Result<(), JournalError> {
        self.connection
            .execute("DELETE FROM tags WHERE id=?1", [tag_id(id)?])?;
        Ok(())
    }
}
