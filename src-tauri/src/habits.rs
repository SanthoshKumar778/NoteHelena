use crate::{
    goals::{uuid, valid_text},
    local_date::parse_local_date,
    productivity_error::ProductivityError,
    storage::Storage,
};
use chrono::{Datelike, Days, Months, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Frequency {
    Daily,
    Weekly,
    Selected,
}

impl Frequency {
    fn key(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Selected => "selected",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogStatus {
    Completed,
    Missed,
}

impl LogStatus {
    fn key(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Missed => "missed",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitInput {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub start_date: String,
    pub frequency: Frequency,
    pub days: Vec<u8>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Habit {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub start_date: String,
    pub frequency: Frequency,
    pub days: Vec<u8>,
    pub paused: bool,
    pub due_today: bool,
    pub schedule_change_date: Option<String>,
    pub paused_today: bool,
    pub today_status: Option<LogStatus>,
    pub current_streak: usize,
    pub longest_streak: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodayHabit {
    id: String,
    name: String,
    today_status: Option<LogStatus>,
}

fn read_status(status: &str) -> rusqlite::Result<LogStatus> {
    match status {
        "completed" => Ok(LogStatus::Completed),
        "missed" => Ok(LogStatus::Missed),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitDay {
    date: String,
    scheduled: bool,
    legacy_log_date: bool,
    status: Option<LogStatus>,
}

#[derive(Clone, Copy)]
struct Revision {
    start: NaiveDate,
    frequency: Frequency,
    days: u8,
    paused: bool,
}
type Logs = BTreeMap<NaiveDate, LogStatus>;

fn date(value: &str) -> Result<NaiveDate, ProductivityError> {
    parse_local_date(value).ok_or(ProductivityError::Invalid("Enter a valid habit date."))
}

fn stored_date(value: String) -> rusqlite::Result<NaiveDate> {
    parse_local_date(&value).ok_or(rusqlite::Error::InvalidQuery)
}

fn schedule(connection: &Connection, id: &str) -> rusqlite::Result<Vec<Revision>> {
    let mut query = connection.prepare_cached("SELECT effective_date,frequency,day_mask,paused FROM habit_schedule_revisions WHERE habit_id=?1 ORDER BY effective_date")?;
    let rows = query.query_map([id], |row| {
        Ok(Revision {
            start: stored_date(row.get(0)?)?,
            frequency: match row.get::<_, String>(1)?.as_str() {
                "daily" => Frequency::Daily,
                "weekly" => Frequency::Weekly,
                "selected" => Frequency::Selected,
                _ => return Err(rusqlite::Error::InvalidQuery),
            },
            days: row.get(2)?,
            paused: row.get(3)?,
        })
    })?;
    rows.collect()
}

fn logs(
    connection: &Connection,
    id: &str,
    from: NaiveDate,
    through: NaiveDate,
) -> rusqlite::Result<Logs> {
    let mut query = connection.prepare_cached("SELECT local_date,status FROM habit_completions WHERE habit_id=?1 AND local_date BETWEEN ?2 AND ?3 ORDER BY local_date")?;
    let rows = query.query_map(params![id, from.to_string(), through.to_string()], |row| {
        Ok((
            stored_date(row.get(0)?)?,
            read_status(&row.get::<_, String>(1)?)?,
        ))
    })?;
    rows.collect()
}

fn revision(schedule: &[Revision], day: NaiveDate) -> Option<Revision> {
    schedule
        .partition_point(|revision| revision.start <= day)
        .checked_sub(1)
        .map(|index| schedule[index])
}

fn matches_day(revision: Revision, day: NaiveDate) -> bool {
    !revision.paused && (revision.days & (1 << day.weekday().num_days_from_sunday())) != 0
}

fn scheduled(schedule: &[Revision], day: NaiveDate) -> bool {
    revision(schedule, day).is_some_and(|selected| matches_day(selected, day))
}

// Count only genuine gaps in the versioned schedule. At most seven days need
// inspection per overlapping revision, even for habits with years of history.
fn scheduled_between(schedule: &[Revision], start: NaiveDate, end: NaiveDate) -> bool {
    if start >= end {
        return false;
    }
    let first = schedule
        .partition_point(|revision| revision.start <= start)
        .saturating_sub(1);
    schedule[first..]
        .iter()
        .enumerate()
        .take_while(|(_, item)| item.start < end)
        .any(|(i, item)| {
            let start = start.max(item.start);
            let end = schedule
                .get(first + i + 1)
                .map_or(end, |next| end.min(next.start));
            start
                .iter_days()
                .take(7)
                .take_while(|day| *day < end)
                .any(|day| matches_day(*item, day))
        })
}

fn streaks(schedule: &[Revision], logs: &Logs, today: NaiveDate) -> (usize, usize) {
    let (mut current, mut longest, mut last) = (0, 0, None);
    for (&day, status) in logs.range(..=today) {
        if *status == LogStatus::Missed {
            current = 0;
            last = None;
        } else {
            if last
                .is_some_and(|previous| scheduled_between(schedule, previous + Days::new(1), day))
            {
                current = 0;
            }
            current += 1;
            longest = longest.max(current);
            last = Some(day);
        }
    }
    if last.is_some_and(|previous| scheduled_between(schedule, previous + Days::new(1), today)) {
        current = 0;
    }
    (current, longest)
}

fn mask(frequency: Frequency, days: &[u8]) -> Result<u8, ProductivityError> {
    if matches!(frequency, Frequency::Daily) {
        return Ok(127);
    }
    if days.iter().any(|day| *day > 6)
        || days.is_empty()
        || (matches!(frequency, Frequency::Weekly) && days.len() != 1)
    {
        return Err(ProductivityError::Invalid(
            "Choose one weekday for a weekly habit or one or more selected days.",
        ));
    }
    Ok(days.iter().fold(0, |mask, day| mask | (1 << day)))
}

fn write_revision(connection: &Connection, id: &str, value: Revision) -> rusqlite::Result<()> {
    connection.execute("INSERT INTO habit_schedule_revisions VALUES (?1,?2,?3,?4,?5)
        ON CONFLICT(habit_id,effective_date) DO UPDATE SET frequency=excluded.frequency, day_mask=excluded.day_mask, paused=excluded.paused",
        params![id, value.start.to_string(), value.frequency.key(), value.days, value.paused])?;
    Ok(())
}

fn next_day(today: NaiveDate) -> Option<NaiveDate> {
    today.succ_opt().filter(|day| day.year() <= 9999)
}

fn edit_schedule(
    connection: &Connection,
    id: &str,
    today: NaiveDate,
    edit: impl FnOnce(Revision) -> Revision,
) -> Result<(), ProductivityError> {
    let schedule = schedule(connection, id)?;
    let current = revision(&schedule, today).ok_or(ProductivityError::Missing(
        "This habit no longer exists for the selected date.",
    ))?;
    let tomorrow = next_day(today).ok_or(ProductivityError::Invalid(
        "No later habit date is supported.",
    ))?;
    let planned = revision(&schedule, tomorrow).unwrap_or(current);
    let requested = edit(planned);
    if requested.frequency == current.frequency
        && requested.days == current.days
        && requested.paused == current.paused
    {
        connection.execute(
            "DELETE FROM habit_schedule_revisions WHERE habit_id=?1 AND effective_date=?2",
            params![id, tomorrow.to_string()],
        )?;
    } else {
        write_revision(
            connection,
            id,
            Revision {
                start: tomorrow,
                ..requested
            },
        )?;
    }
    Ok(())
}

impl Storage {
    pub fn list_habits(&self, today: &str) -> Result<Vec<Habit>, ProductivityError> {
        let today = date(today)?;
        let mut query = self.connection.prepare_cached("SELECT id,name,description,category,start_date FROM habits ORDER BY name COLLATE NOCASE,id")?;
        let mut rows = query.query([])?;
        let mut habits = Vec::new();
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let start: String = row.get(4)?;
            let schedule = schedule(&self.connection, &id)?;
            let effective = revision(&schedule, today)
                .or_else(|| schedule.first().copied())
                .ok_or(rusqlite::Error::InvalidQuery)?;
            let selected = next_day(today)
                .and_then(|day| revision(&schedule, day))
                .unwrap_or(effective);
            let logs = logs(&self.connection, &id, date(&start)?, today)?;
            let (current_streak, longest_streak) = streaks(&schedule, &logs, today);
            let today_status = logs.get(&today).copied();
            habits.push(Habit {
                id,
                name: row.get(1)?,
                description: row.get(2)?,
                category: row.get(3)?,
                start_date: start,
                frequency: selected.frequency,
                days: (0..7)
                    .filter(|day| selected.days & (1 << day) != 0)
                    .collect(),
                paused: selected.paused,
                paused_today: effective.paused,
                schedule_change_date: (selected.start > today).then(|| selected.start.to_string()),
                due_today: scheduled(&schedule, today) || today_status.is_some(),
                today_status,
                current_streak,
                longest_streak,
            });
        }
        Ok(habits)
    }

    pub fn today_habits(&self, today: &str) -> Result<Vec<TodayHabit>, ProductivityError> {
        let weekday_mask = 1 << date(today)?.weekday().num_days_from_sunday();
        let mut query = self.connection.prepare_cached(
            "SELECT h.id,h.name,log.status FROM habits h
             LEFT JOIN habit_completions log ON log.habit_id=h.id AND log.local_date=?1
             LEFT JOIN habit_schedule_revisions rev ON rev.habit_id=h.id AND rev.effective_date=(
                SELECT effective_date FROM habit_schedule_revisions
                WHERE habit_id=h.id AND effective_date<=?1 ORDER BY effective_date DESC LIMIT 1
             )
             WHERE log.status IS NOT NULL OR (rev.paused=0 AND rev.day_mask & ?2 <> 0)
             ORDER BY h.name COLLATE NOCASE,h.id",
        )?;
        let rows = query.query_map(params![today, weekday_mask], |row| {
            Ok(TodayHabit {
                id: row.get(0)?,
                name: row.get(1)?,
                today_status: row
                    .get::<_, Option<String>>(2)?
                    .as_deref()
                    .map(read_status)
                    .transpose()?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_habit(
        &mut self,
        input: HabitInput,
        today: &str,
        create: bool,
    ) -> Result<(), ProductivityError> {
        let id = uuid(&input.id)?;
        let today = date(today)?;
        let start = date(&input.start_date)?;
        let (name, description, category) = (
            input.name.trim(),
            input.description.trim(),
            input.category.trim(),
        );
        if !valid_text(name, 1, 160)
            || !valid_text(description, 0, 2000)
            || !valid_text(category, 0, 80)
            || start > today
        {
            return Err(ProductivityError::Invalid("Use a name of 1–160 characters, a description up to 2,000, a category up to 80 and a start date on or before today."));
        }
        let days = mask(input.frequency, &input.days)?;
        let transaction = self.connection.transaction()?;
        if create {
            let inserted = transaction.execute(
                "INSERT INTO habits (id,name,description,category,start_date)
                VALUES (?1,?2,?3,?4,?5) ON CONFLICT(id) DO NOTHING",
                params![id, name, description, category, start.to_string()],
            )?;
            if inserted != 0 {
                write_revision(
                    &transaction,
                    &id,
                    Revision {
                        start,
                        frequency: input.frequency,
                        days,
                        paused: false,
                    },
                )?;
            }
        } else {
            edit_schedule(&transaction, &id, today, |previous| Revision {
                frequency: input.frequency,
                days,
                ..previous
            })?;
            transaction.execute(
                "UPDATE habits SET name=?1,description=?2,category=?3 WHERE id=?4",
                params![name, description, category, id],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn pause_habit(
        &mut self,
        id: &str,
        today: &str,
        paused: bool,
    ) -> Result<(), ProductivityError> {
        let id = uuid(id)?;
        let today = date(today)?;
        let transaction = self.connection.transaction()?;
        edit_schedule(&transaction, &id, today, |previous| Revision {
            paused,
            ..previous
        })?;
        transaction.commit()?;
        Ok(())
    }

    pub fn delete_habit(&mut self, id: &str) -> Result<(), ProductivityError> {
        self.connection
            .execute("DELETE FROM habits WHERE id=?1", [uuid(id)?])?;
        Ok(())
    }

    pub fn set_habit_log(
        &mut self,
        id: &str,
        day: &str,
        today: &str,
        status: Option<LogStatus>,
    ) -> Result<(), ProductivityError> {
        let id = uuid(id)?;
        let date_value = date(day)?;
        if date_value > date(today)? {
            return Err(ProductivityError::Invalid(
                "Choose a habit date on or before today.",
            ));
        }
        let transaction = self.connection.transaction()?;
        let schedule = schedule(&transaction, &id)?;
        if schedule.is_empty() {
            return Err(ProductivityError::Missing("This habit no longer exists."));
        }
        if !scheduled(&schedule, date_value) {
            let eligible: bool = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM habit_log_exceptions WHERE habit_id=?1 AND local_date=?2)",
                params![id, day], |row| row.get(0),
            )?;
            if !eligible {
                return Err(ProductivityError::Invalid(
                    "This habit was not scheduled for that date.",
                ));
            }
        }
        if let Some(status) = status {
            transaction.execute(
                "INSERT INTO habit_completions VALUES (?1,?2,?3)
                ON CONFLICT(habit_id,local_date) DO UPDATE SET status=excluded.status",
                params![id, day, status.key()],
            )?;
        } else {
            transaction.execute(
                "DELETE FROM habit_completions WHERE habit_id=?1 AND local_date=?2",
                params![id, day],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn habit_history(
        &self,
        id: &str,
        month: &str,
        today: &str,
    ) -> Result<Vec<HabitDay>, ProductivityError> {
        let id = uuid(id)?;
        let today = date(today)?;
        let start = date(month)?;
        if start.day() != 1 || start > today {
            return Err(ProductivityError::Invalid(
                "Choose a month on or before today.",
            ));
        }
        let end = start + Months::new(1);
        let schedule = schedule(&self.connection, &id)?;
        if schedule.is_empty() {
            return Err(ProductivityError::Missing("This habit no longer exists."));
        }
        let logs = logs(&self.connection, &id, start, today.min(end - Days::new(1)))?;
        let mut query = self.connection.prepare_cached(
            "SELECT local_date FROM habit_log_exceptions WHERE habit_id=?1 AND local_date >= ?2 AND local_date < ?3",
        )?;
        let exceptions = query
            .query_map(params![id, start.to_string(), end.to_string()], |row| {
                stored_date(row.get(0)?)
            })?
            .collect::<rusqlite::Result<BTreeSet<_>>>()?;
        Ok(start
            .iter_days()
            .take_while(|day| *day < end)
            .map(|day| HabitDay {
                date: day.to_string(),
                scheduled: scheduled(&schedule, day),
                legacy_log_date: exceptions.contains(&day),
                status: logs.get(&day).copied(),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn input(id: &str, frequency: Frequency, days: Vec<u8>) -> HabitInput {
        HabitInput {
            id: id.into(),
            name: "Read".into(),
            description: "A chapter".into(),
            category: "Study".into(),
            start_date: "2024-01-01".into(),
            frequency,
            days,
        }
    }

    #[test]
    fn persists_logs_and_counts_weekly_occurrences_with_corrections() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let id = Uuid::new_v4().to_string();
        let today = "2024-01-16";
        storage
            .save_habit(input(&id, Frequency::Weekly, vec![1]), today, true)
            .unwrap();
        assert!(storage
            .set_habit_log(&id, "2024-01-02", today, Some(LogStatus::Completed))
            .is_err());
        assert!(storage
            .set_habit_log(&id, "2024-01-22", today, Some(LogStatus::Completed))
            .is_err());
        for day in ["2024-01-01", "2024-01-08", "2024-01-15", "2024-01-15"] {
            storage
                .set_habit_log(&id, day, today, Some(LogStatus::Completed))
                .unwrap();
        }
        let habit = storage.list_habits(today).unwrap().pop().unwrap();
        assert!(!habit.due_today);
        assert_eq!((habit.current_streak, habit.longest_streak), (3, 3));
        assert_eq!(
            storage
                .connection
                .query_row("SELECT count(*) FROM habit_completions", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            3
        );
        storage
            .set_habit_log(&id, "2024-01-08", today, Some(LogStatus::Missed))
            .unwrap();
        assert_eq!(storage.list_habits(today).unwrap()[0].current_streak, 1);
        storage.close().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let days = storage.habit_history(&id, "2024-01-01", today).unwrap();
        assert_eq!(days[7].status, Some(LogStatus::Missed));
        storage
            .set_habit_log(&id, "2024-01-08", today, Some(LogStatus::Completed))
            .unwrap();
        assert_eq!(storage.list_habits(today).unwrap()[0].longest_streak, 3);
        storage.delete_habit(&id).unwrap();
        assert!(storage.list_habits(today).unwrap().is_empty());
        assert_eq!(
            storage
                .connection
                .query_row("SELECT count(*) FROM habit_completions", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }

    #[test]
    fn dashboard_projection_matches_due_habits_and_only_returns_today_status() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let daily = Uuid::new_v4().to_string();
        let weekly = Uuid::new_v4().to_string();
        let today = "2024-01-02";
        storage
            .save_habit(input(&daily, Frequency::Daily, vec![]), today, true)
            .unwrap();
        storage
            .save_habit(input(&weekly, Frequency::Weekly, vec![1]), today, true)
            .unwrap();
        storage
            .set_habit_log(&daily, "2024-01-01", today, Some(LogStatus::Missed))
            .unwrap();
        assert_eq!(storage.today_habits(today).unwrap().len(), 1);
        assert_eq!(storage.today_habits(today).unwrap()[0].today_status, None);
        storage
            .set_habit_log(&daily, today, today, Some(LogStatus::Completed))
            .unwrap();
        storage.pause_habit(&daily, today, true).unwrap();
        for day in [today, "2024-01-03", "2024-01-08"] {
            let full = storage
                .list_habits(day)
                .unwrap()
                .into_iter()
                .filter(|habit| habit.due_today)
                .map(|habit| (habit.id, habit.name, habit.today_status))
                .collect::<Vec<_>>();
            let compact = storage
                .today_habits(day)
                .unwrap()
                .into_iter()
                .map(|habit| (habit.id, habit.name, habit.today_status))
                .collect::<Vec<_>>();
            assert_eq!(compact, full);
        }
    }

    #[test]
    fn schedules_and_pauses_preserve_past_days_and_unlogged_today_does_not_break_streak() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let id = Uuid::new_v4().to_string();
        storage
            .save_habit(input(&id, Frequency::Daily, vec![]), "2024-01-01", true)
            .unwrap();
        for day in ["2024-01-01", "2024-01-02"] {
            storage
                .set_habit_log(&id, day, day, Some(LogStatus::Completed))
                .unwrap();
        }
        assert_eq!(
            storage.list_habits("2024-01-03").unwrap()[0].current_streak,
            2
        );
        assert_eq!(
            storage.list_habits("2024-01-04").unwrap()[0].current_streak,
            0
        );
        storage.pause_habit(&id, "2024-01-03", true).unwrap();
        let today = &storage.list_habits("2024-01-03").unwrap()[0];
        assert!(today.due_today && !today.paused_today && today.paused);
        assert_eq!(today.schedule_change_date.as_deref(), Some("2024-01-04"));
        storage
            .set_habit_log(&id, "2024-01-03", "2024-01-03", Some(LogStatus::Completed))
            .unwrap();
        storage
            .set_habit_log(&id, "2024-01-03", "2024-01-03", None)
            .unwrap();
        storage
            .set_habit_log(&id, "2024-01-03", "2024-01-03", Some(LogStatus::Completed))
            .unwrap();
        assert!(!storage.list_habits("2024-01-04").unwrap()[0].due_today);
        storage
            .save_habit(
                input(&id, Frequency::Selected, vec![0, 5]),
                "2024-01-04",
                false,
            )
            .unwrap();
        storage.pause_habit(&id, "2024-01-04", false).unwrap();
        storage.pause_habit(&id, "2024-01-04", true).unwrap();
        storage.pause_habit(&id, "2024-01-04", false).unwrap();
        assert_eq!(storage.list_habits("2024-01-04").unwrap()[0].days, [0, 5]);
        let habit = &storage.list_habits("2024-01-05").unwrap()[0];
        assert!(habit.due_today);
        assert_eq!(habit.current_streak, 3);
        storage
            .set_habit_log(&id, "2024-01-05", "2024-01-05", Some(LogStatus::Completed))
            .unwrap();
        let history = storage
            .habit_history(&id, "2024-01-01", "2024-01-05")
            .unwrap();
        assert!(
            history[0].scheduled
                && history[2].scheduled
                && !history[3].scheduled
                && history[4].scheduled
        );
        assert_eq!(
            storage.list_habits("2024-01-05").unwrap()[0].current_streak,
            4
        );
        assert!(storage
            .save_habit(
                input(&id, Frequency::Weekly, vec![2, 4]),
                "2024-01-05",
                false
            )
            .is_err());
    }
}
