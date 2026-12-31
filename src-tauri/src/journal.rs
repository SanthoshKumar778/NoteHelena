use crate::{local_date::parse_local_date, storage::Storage};
use chrono::{DateTime, Datelike, LocalResult, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityInput {
    pub id: String,
    pub title: String,
    pub description: String,
    pub date: String,
    pub category: String,
    pub start_time: String,
    pub end_time: String,
    pub time_zone: String,
    pub completed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub(crate) id: String,
    pub(crate) title: String,
    description: String,
    date: String,
    category: String,
    start_time: String,
    end_time: String,
    time_zone: Option<String>,
    completed: bool,
    created_at: i64,
    pub(crate) updated_at: i64,
}

#[derive(Debug)]
pub enum JournalError {
    Invalid(&'static str),
    NotFound,
    Conflict(Box<Activity>, Option<Vec<String>>),
    Database(rusqlite::Error),
}

impl From<rusqlite::Error> for JournalError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

pub(crate) const FIELDS: &str =
    "id, title, description, activity_date, category, start_at, end_at, time_zone, completed, created_at, updated_at";

pub(crate) fn time_label(
    row: &Row<'_>,
    column: usize,
    zone: Option<&str>,
) -> rusqlite::Result<String> {
    let Some(ms) = row.get::<_, Option<i64>>(column)? else {
        return Ok(String::new());
    };
    let instant = DateTime::from_timestamp_millis(ms);
    let time_zone = zone.and_then(|value| value.parse::<Tz>().ok());
    match (instant, time_zone) {
        (Some(instant), Some(time_zone)) => Ok(instant
            .with_timezone(&time_zone)
            .format("%H:%M")
            .to_string()),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

pub(crate) fn read_activity(row: &Row<'_>) -> rusqlite::Result<Activity> {
    let zone: Option<String> = row.get(7)?;
    Ok(Activity {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        date: row.get(3)?,
        category: row.get(4)?,
        start_time: time_label(row, 5, zone.as_deref())?,
        end_time: time_label(row, 6, zone.as_deref())?,
        time_zone: zone,
        completed: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

fn date(value: &str) -> Result<NaiveDate, JournalError> {
    parse_local_date(value).ok_or(JournalError::Invalid("Use a valid activity date."))
}

fn time(value: &str) -> Result<NaiveTime, JournalError> {
    NaiveTime::parse_from_str(value, "%H:%M")
        .ok()
        .filter(|time| time.format("%H:%M").to_string() == value)
        .ok_or(JournalError::Invalid("Use a valid start and end time."))
}

pub(crate) fn id(value: &str) -> Result<Uuid, JournalError> {
    Uuid::parse_str(value).map_err(|_| JournalError::Invalid("Invalid activity ID."))
}

enum Schedule {
    AllDay { end: String },
    Timed { start: i64, end: i64, zone: Tz },
}

fn schedule(input: &ActivityInput, day: NaiveDate) -> Result<Schedule, JournalError> {
    if input.start_time.is_empty() && input.end_time.is_empty() {
        let end = day
            .succ_opt()
            .ok_or(JournalError::Invalid("This activity date is out of range."))?;
        return Ok(Schedule::AllDay {
            end: end.format("%Y-%m-%d").to_string(),
        });
    }

    let start = time(&input.start_time)?;
    let end = time(&input.end_time)?;
    if start >= end {
        return Err(JournalError::Invalid(
            "End time must be after start time on the activity date.",
        ));
    }
    let zone: Tz = input
        .time_zone
        .parse()
        .map_err(|_| JournalError::Invalid("The activity time zone is unavailable."))?;
    let resolve = |time| match zone.from_local_datetime(&day.and_time(time)) {
        LocalResult::Single(instant) => Ok(instant.timestamp_millis()),
        LocalResult::None => Err(JournalError::Invalid(
            "This time does not exist on that date. Choose another time.",
        )),
        LocalResult::Ambiguous(_, _) => Err(JournalError::Invalid(
            "This time occurs twice on that date. Choose an unambiguous time.",
        )),
    };
    Ok(Schedule::Timed {
        start: resolve(start)?,
        end: resolve(end)?,
        zone,
    })
}

#[derive(Serialize)]
pub struct CalendarWindow {
    pub counts: Vec<(String, u64)>,
    pub activities: Vec<Activity>,
}

impl Storage {
    pub fn list_activities(&self, start: &str, end: &str) -> Result<Vec<Activity>, JournalError> {
        let days = (date(end)? - date(start)?).num_days();
        if !(1..=62).contains(&days) {
            return Err(JournalError::Invalid(
                "Choose a date range of 1 to 62 days.",
            ));
        }
        let mut query = self.connection.prepare_cached(&format!(
            "SELECT {FIELDS} FROM calendar_events
             WHERE activity_date >= ?1 AND activity_date < ?2
             ORDER BY activity_date, start_at, created_at, id"
        ))?;
        let rows = query.query_map(params![start, end], read_activity)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn calendar_window(
        &self,
        start: &str,
        end: &str,
        day: &str,
    ) -> Result<CalendarWindow, JournalError> {
        let days = (date(end)? - date(start)?).num_days();
        date(day)?;
        if !(1..=62).contains(&days) || day < start || day >= end {
            return Err(JournalError::Invalid(
                "Choose a day within a calendar range of 1 to 62 days.",
            ));
        }
        let snapshot = self.connection.unchecked_transaction()?;
        let counts = {
            let mut query = snapshot.prepare_cached(
                "SELECT activity_date, count(*) FROM calendar_events
                 WHERE activity_date >= ?1 AND activity_date < ?2 GROUP BY activity_date",
            )?;
            let rows =
                query.query_map(params![start, end], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let activities = {
            let mut query = snapshot.prepare_cached(&format!(
                "SELECT {FIELDS} FROM calendar_events WHERE activity_date=?1
                 ORDER BY start_at, created_at, id",
            ))?;
            let rows = query.query_map([day], read_activity)?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        snapshot.commit()?;
        Ok(CalendarWindow { counts, activities })
    }

    pub fn save_activity(
        &mut self,
        input: ActivityInput,
        expected_updated_at: Option<i64>,
    ) -> Result<Activity, JournalError> {
        let transaction = self.connection.transaction()?;
        let activity = write_activity(&transaction, input, expected_updated_at)?;
        transaction.commit()?;
        Ok(activity)
    }

    pub fn delete_activity(&mut self, value: &str) -> Result<(), JournalError> {
        let id = id(value)?.to_string();
        self.connection
            .execute("DELETE FROM calendar_events WHERE id = ?1", [id])?;
        Ok(())
    }
}

pub(crate) fn write_activity(
    transaction: &rusqlite::Transaction<'_>,
    input: ActivityInput,
    expected_updated_at: Option<i64>,
) -> Result<Activity, JournalError> {
    let id = id(&input.id)?.to_string();
    let day = date(&input.date)?;
    if day.year() > 9998 {
        return Err(JournalError::Invalid(
            "Choose an activity date before year 9999.",
        ));
    }
    let title = input.title.trim();
    let category = input.category.trim();
    if !(1..=160).contains(&title.chars().count()) {
        return Err(JournalError::Invalid(
            "Enter a title of 1 to 160 characters.",
        ));
    }
    if input.description.chars().count() > 10_000
        || category.chars().count() > 80
        || [title, category, input.description.as_str()]
            .iter()
            .any(|field| field.contains('\0'))
    {
        return Err(JournalError::Invalid("Use a description of up to 10,000 characters and a category of up to 80 characters without null characters."));
    }

    let schedule = schedule(&input, day)?;
    let (start_date, end_date, start_at, end_at, zone) = match &schedule {
        Schedule::AllDay { end } => (
            Some(input.date.as_str()),
            Some(end.as_str()),
            None,
            None,
            None,
        ),
        Schedule::Timed { start, end, zone } => {
            (None, None, Some(*start), Some(*end), Some(zone.name()))
        }
    };

    let current = transaction
        .query_row(
            &format!("SELECT {FIELDS} FROM calendar_events WHERE id = ?1"),
            [&id],
            read_activity,
        )
        .optional()?;
    let now = Utc::now().timestamp_millis();
    match (current, expected_updated_at) {
        (Some(current), None)
            if current.title == title
                && current.description == input.description
                && current.date == input.date
                && current.category == category
                && current.completed == input.completed
                && current.start_time == input.start_time
                && current.end_time == input.end_time
                && current.time_zone.as_deref() == zone =>
        {
            return Ok(current)
        }
        (Some(current), Some(expected)) if current.updated_at == expected => {
            let changed = transaction.execute(
                "UPDATE calendar_events SET title=?2, description=?3, activity_date=?4,
                    category=?5, completed=?6, start_date=?7, end_date=?8, start_at=?9,
                    end_at=?10, time_zone=?11, updated_at=max(updated_at+1, ?12)
                 WHERE id=?1 AND updated_at=?13",
                params![
                    id,
                    title,
                    input.description,
                    input.date,
                    category,
                    input.completed,
                    start_date,
                    end_date,
                    start_at,
                    end_at,
                    zone,
                    now,
                    expected
                ],
            )?;
            if changed != 1 {
                return Err(JournalError::NotFound);
            }
        }
        (Some(current), _) => return Err(JournalError::Conflict(Box::new(current), None)),
        (None, Some(_)) => return Err(JournalError::NotFound),
        (None, None) => {
            transaction.execute(
                "INSERT INTO calendar_events (id, title, description, activity_date, category,
                    completed, start_date, end_date, start_at, end_at, time_zone, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
                params![id, title, input.description, input.date, category, input.completed,
                    start_date, end_date, start_at, end_at, zone, now],
            )?;
        }
    }
    let activity = transaction
        .query_row(
            &format!("SELECT {FIELDS} FROM calendar_events WHERE id = ?1"),
            [&id],
            read_activity,
        )
        .optional()?
        .ok_or(JournalError::NotFound)?;
    Ok(activity)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn activity(date: &str, title: &str) -> ActivityInput {
        ActivityInput {
            id: Uuid::new_v4().to_string(),
            title: title.into(),
            description: "Journal text".into(),
            date: date.into(),
            category: "Personal".into(),
            start_time: String::new(),
            end_time: String::new(),
            time_zone: "America/New_York".into(),
            completed: false,
        }
    }

    #[test]
    fn creates_multiple_activities_and_edits_moves_deletes_without_duplicates() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let first = storage
            .save_activity(activity("2024-02-29", "First"), None)
            .unwrap();
        let mut other = activity("2024-02-29", "Second");
        let other_id = other.id.clone();
        storage.save_activity(other, None).unwrap();
        other = activity("2024-02-29", "Second");
        other.id.clone_from(&other_id);
        let retried = storage.save_activity(other, None).unwrap();
        assert_eq!(retried.id, other_id);
        assert_eq!(
            storage
                .list_activities("2024-02-01", "2024-03-01")
                .unwrap()
                .len(),
            2
        );
        let mut edit = activity("2024-03-01", "Moved");
        edit.id = first.id;
        edit.completed = true;
        edit.start_time = "09:15".into();
        edit.end_time = "10:45".into();
        let changed = storage.save_activity(edit, Some(first.updated_at)).unwrap();
        assert!(changed.completed);
        assert_eq!(changed.title, "Moved");
        assert_eq!(changed.created_at, first.created_at);
        assert!(changed.updated_at >= changed.created_at);
        assert_eq!(
            (&changed.start_time[..], &changed.end_time[..]),
            ("09:15", "10:45")
        );
        storage.delete_activity(&other_id).unwrap();
        storage.delete_activity(&other_id).unwrap();
        assert!(storage
            .list_activities("2024-02-01", "2024-03-01")
            .unwrap()
            .is_empty());
        storage.close().unwrap();
        let storage = Storage::open(root.path()).unwrap();
        let saved = storage.list_activities("2024-03-01", "2024-04-01").unwrap();
        assert_eq!(saved.len(), 1);
        assert!(saved[0].completed);
        assert_eq!(saved[0].title, "Moved");
        assert_eq!(saved[0].description, "Journal text");
        assert_eq!(saved[0].category, "Personal");
        assert_eq!(saved[0].date, "2024-03-01");
        assert_eq!(saved[0].time_zone.as_deref(), Some("America/New_York"));
        assert_eq!(saved[0].start_time, "09:15");
    }

    #[test]
    fn validates_dates_bounds_and_dst_without_persisting_invalid_data() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        for invalid in ["2023-02-29", "2024-2-09", "0000-01-01", "9999-12-31"] {
            assert!(matches!(
                storage.save_activity(activity(invalid, "X"), None),
                Err(JournalError::Invalid(_))
            ));
        }
        for (date, start, end) in [
            ("2024-03-10", "02:30", "03:30"),
            ("2024-11-03", "01:30", "02:30"),
            ("2024-05-01", "12:00", "11:59"),
            ("2024-05-01", "12:00", ""),
        ] {
            let mut invalid = activity(date, "X");
            invalid.start_time = start.into();
            invalid.end_time = end.into();
            assert!(matches!(
                storage.save_activity(invalid, None),
                Err(JournalError::Invalid(_))
            ));
        }
        assert!(matches!(
            storage.list_activities("2024-01-01", "2024-05-01"),
            Err(JournalError::Invalid(_))
        ));
        assert!(matches!(
            storage.list_activities("2024-04-01", "2024-03-01"),
            Err(JournalError::Invalid(_))
        ));
        assert!(matches!(
            storage.save_activity(activity("2024-03-01", "X"), Some(1)),
            Err(JournalError::NotFound)
        ));
        assert!(matches!(
            storage.save_activity(activity("2024-03-01", "  "), None),
            Err(JournalError::Invalid(_))
        ));
        assert!(storage
            .list_activities("2024-03-01", "2024-04-01")
            .unwrap()
            .is_empty());

        for (day, expected_hours) in [("2024-03-10", 2), ("2024-11-03", 4)] {
            let mut valid = activity(day, "Valid across DST");
            valid.start_time = "00:30".into();
            valid.end_time = "03:30".into();
            let saved = storage.save_activity(valid, None).unwrap();
            let hours: i64 = storage
                .connection
                .query_row(
                    "SELECT (end_at - start_at) / 3600000 FROM calendar_events WHERE id = ?",
                    [saved.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(hours, expected_hours);
        }
    }

    #[test]
    fn updates_and_creation_retries_cannot_overwrite_a_committed_revision() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let initial = activity("2024-02-29", "Original");
        let id = initial.id.clone();
        let first = storage.save_activity(initial, None).unwrap();
        let edit = |title| ActivityInput {
            id: id.clone(),
            ..activity("2024-02-29", title)
        };
        let retry = storage.save_activity(edit("Original"), None).unwrap();
        assert_eq!(retry.updated_at, first.updated_at);

        let next = storage
            .save_history_activity(edit("From History"), vec![], first.updated_at)
            .unwrap();
        assert!(next.updated_at > first.updated_at);
        for expected in [Some(first.updated_at), None] {
            match storage.save_activity(edit("Old draft"), expected) {
                Err(JournalError::Conflict(current, None)) => {
                    assert_eq!(current.updated_at, next.updated_at);
                    assert_eq!(current.title, "From History");
                }
                result => panic!("expected conflict, got {result:?}"),
            }
            let value: (String, i64) = storage
                .connection
                .query_row(
                    "SELECT title, updated_at FROM calendar_events WHERE id=?1",
                    [&id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .unwrap();
            assert_eq!(value, ("From History".into(), next.updated_at));
        }
        let resolved = storage
            .save_activity(edit("Merged"), Some(next.updated_at))
            .unwrap();
        assert_eq!(resolved.title, "Merged");
        assert_eq!(
            storage
                .list_activities("2024-02-29", "2024-03-01")
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn calendar_summaries_cover_the_range_but_only_hydrate_the_selected_day() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        for day in ["2024-02-20", "2024-02-29", "2024-02-29", "2024-03-01"] {
            let mut input = activity(day, "Saved");
            input.description = "details".into();
            storage.save_activity(input, None).unwrap();
        }
        let window = storage
            .calendar_window("2024-02-01", "2024-03-01", "2024-02-29")
            .unwrap();
        assert_eq!(
            window.counts,
            [("2024-02-20".into(), 1), ("2024-02-29".into(), 2)]
        );
        assert_eq!(window.activities.len(), 2);
        assert!(window
            .activities
            .iter()
            .all(|entry| entry.date == "2024-02-29" && entry.description == "details"));
        let empty = storage
            .calendar_window("2024-02-01", "2024-03-01", "2024-02-01")
            .unwrap();
        assert_eq!(window.counts, empty.counts);
        assert!(empty.activities.is_empty());
        assert!(storage
            .calendar_window("2024-02-01", "2024-03-01", "2024-03-01")
            .is_err());
    }

    #[test]
    fn date_range_query_uses_index() {
        let root = tempfile::tempdir().unwrap();
        let storage = Storage::open(root.path()).unwrap();
        let plan: String = storage.connection.query_row(
            &format!("EXPLAIN QUERY PLAN SELECT {FIELDS} FROM calendar_events WHERE activity_date >= ?1 AND activity_date < ?2 ORDER BY activity_date, start_at, created_at, id"),
            ["2024-03-01", "2024-04-01"],
            |row| row.get(3),
        ).unwrap();
        assert!(plan.contains("calendar_events_activity_date"), "{plan}");
    }
}
