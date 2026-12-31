use crate::{
    local_date::parse_local_date, productivity_error::ProductivityError, storage::Storage,
};
use chrono::{Days, Local, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalInput {
    pub id: String,
    pub title: String,
    pub description: String,
    pub target_date: Option<String>,
    pub start_date: Option<String>,
    #[serde(default)]
    pub category: String,
    pub milestones: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Milestone {
    pub id: String,
    pub label: String,
    pub completed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: String,
    pub title: String,
    pub description: String,
    pub target_date: Option<String>,
    pub completed: bool,
    pub status: String,
    pub progress: u8,
    pub category: String,
    pub start_date: String,
    pub timing: Option<&'static str>,
    pub milestones: Vec<Milestone>,
    pub updated_at: i64,
}

pub(crate) fn load_goals(
    connection: &Connection,
    limit: i64,
    today: NaiveDate,
    active_only: bool,
) -> rusqlite::Result<Vec<Goal>> {
    let mut query = connection.prepare_cached(
        "WITH selected AS (
            SELECT * FROM goals WHERE NOT ?2 OR status IN ('not_started', 'in_progress')
            ORDER BY (status = 'archived'), (status = 'completed'), updated_at DESC, id LIMIT ?1
         )
         SELECT g.id, g.title, g.description, g.target_date, g.status,
                m.id, m.label, m.completed_at IS NOT NULL, g.progress, g.category, g.start_date, g.updated_at
         FROM selected g LEFT JOIN goal_milestones m ON m.goal_id = g.id
         ORDER BY (g.status = 'archived'), (g.status = 'completed'), g.updated_at DESC, g.id, m.position",
    )?;
    let mut rows = query.query(params![limit, active_only])?;
    let mut goals: Vec<Goal> = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        if goals.last().is_none_or(|goal| goal.id != id) {
            let status: String = row.get(4)?;
            let target_date: Option<String> = row.get(3)?;
            let timing = goal_timing(&status, target_date.as_deref(), today);
            goals.push(Goal {
                id,
                title: row.get(1)?,
                description: row.get(2)?,
                target_date,
                completed: status == "completed",
                status,
                progress: row.get(8)?,
                category: row.get(9)?,
                start_date: row.get(10)?,
                timing,
                updated_at: row.get(11)?,
                milestones: Vec::new(),
            });
        }
        if let Some(id) = row.get::<_, Option<String>>(5)? {
            goals
                .last_mut()
                .expect("goal was added")
                .milestones
                .push(Milestone {
                    id,
                    label: row.get(6)?,
                    completed: row.get(7)?,
                });
        }
    }
    Ok(goals)
}

pub(crate) fn completion_events(
    connection: &Connection,
    from: i64,
    until: i64,
) -> rusqlite::Result<Vec<(String, i64)>> {
    let mut query = connection.prepare_cached(
        "SELECT goal_id, occurred_at FROM goal_achievements WHERE occurred_at >= ?1 AND occurred_at < ?2",
    )?;
    let rows = query.query_map(params![from, until], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}

pub(crate) fn uuid(value: &str) -> Result<String, ProductivityError> {
    Uuid::parse_str(value)
        .map(|uuid| uuid.to_string())
        .map_err(|_| ProductivityError::Invalid("Invalid record ID."))
}

pub(crate) fn valid_text(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.chars().count()) && !value.contains('\0')
}

fn goal_timing(status: &str, date: Option<&str>, today: NaiveDate) -> Option<&'static str> {
    if !matches!(status, "not_started" | "in_progress") {
        return None;
    }
    let date = parse_local_date(date?)?;
    if date < today {
        Some("overdue")
    } else if date <= today + Days::new(7) {
        Some("upcoming")
    } else {
        None
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalStatus {
    NotStarted,
    InProgress,
    Completed,
    Archived,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalUpdate {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub start_date: String,
    pub target_date: Option<String>,
    pub status: GoalStatus,
    pub progress: u8,
    pub milestone_edit: Option<MilestoneEdit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MilestoneEdit {
    expected_updated_at: i64,
    rows: Vec<MilestoneDraft>,
    confirm_removal: bool,
}

#[derive(Deserialize)]
struct MilestoneDraft {
    id: Option<String>,
    label: String,
}

fn edit_milestones(
    connection: &Connection,
    id: &str,
    edit: MilestoneEdit,
) -> Result<(), ProductivityError> {
    let revision: Option<i64> = connection
        .query_row("SELECT updated_at FROM goals WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    if revision != Some(edit.expected_updated_at) {
        return Err(ProductivityError::Invalid(
            "This goal changed. Reopen the latest version before editing its milestones.",
        ));
    }
    if edit.rows.len() > 20
        || edit
            .rows
            .iter()
            .any(|row| !valid_text(row.label.trim(), 1, 160))
    {
        return Err(ProductivityError::Invalid(
            "Enter up to 20 milestones, each with 1–160 characters.",
        ));
    }
    let mut query =
        connection.prepare("SELECT id, completed_at FROM goal_milestones WHERE goal_id = ?1")?;
    let mut retained = query
        .query_map([id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?))
        })?
        .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()?;
    let mut rows = Vec::with_capacity(edit.rows.len());
    for row in edit.rows {
        let (key, completed_at) = match row.id {
            Some(key) => {
                let key = uuid(&key)?;
                let completed_at = retained.remove(&key).ok_or(ProductivityError::Invalid(
                    "Each existing milestone must belong to this goal and appear only once.",
                ))?;
                (key, completed_at)
            }
            None => (Uuid::new_v4().to_string(), None),
        };
        rows.push((key, row.label, completed_at));
    }
    if !retained.is_empty() && !edit.confirm_removal {
        return Err(ProductivityError::Invalid(
            "Confirm the milestone removals before saving.",
        ));
    }
    connection.execute("DELETE FROM goal_milestones WHERE goal_id = ?1", [id])?;
    let mut insert = connection.prepare("INSERT INTO goal_milestones (id, goal_id, label, position, completed_at) VALUES (?1, ?2, ?3, ?4, ?5)")?;
    for (position, (key, label, completed_at)) in rows.into_iter().enumerate() {
        insert.execute(params![key, id, label.trim(), position, completed_at])?;
    }
    Ok(())
}

fn goal_fields(
    title: &str,
    description: &str,
    category: &str,
    start: &str,
    target: Option<&str>,
) -> Result<(), ProductivityError> {
    if !valid_text(title, 1, 160)
        || !valid_text(description, 0, 2000)
        || !valid_text(category, 0, 80)
    {
        return Err(ProductivityError::Invalid(
            "Use a title of 1–160 characters, a description up to 2,000, and a category up to 80.",
        ));
    }
    let start =
        parse_local_date(start).ok_or(ProductivityError::Invalid("Enter a valid start date."))?;
    if target.is_some_and(|date| parse_local_date(date).is_none_or(|date| date < start)) {
        return Err(ProductivityError::Invalid(
            "Choose a target date on or after the start date.",
        ));
    }
    Ok(())
}

fn write_progress(
    connection: &Connection,
    id: &str,
    status: &str,
    progress: u8,
    now: i64,
) -> Result<(), ProductivityError> {
    let (previous, previous_progress): (String, u8) = connection
        .query_row(
            "SELECT status, progress FROM goals WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or(ProductivityError::Missing("This goal no longer exists."))?;
    connection.execute("UPDATE goals SET status = ?1, progress = ?2, updated_at = max(updated_at + 1, ?3) WHERE id = ?4",
        params![status, progress, now, id])?;
    if status == "completed" && previous != "completed" {
        // Restoring a completed archived goal preserves its existing achievement.
        let restored = previous == "archived"
            && previous_progress == 100
            && connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM goal_achievements WHERE goal_id = ?1)",
                [id],
                |row| row.get::<_, bool>(0),
            )?;
        if !restored {
            connection.execute(
                "INSERT INTO goal_achievements (goal_id, occurred_at) VALUES (?1, ?2)",
                params![id, now],
            )?;
        }
    }
    Ok(())
}

impl Storage {
    pub fn list_goals(&self) -> Result<Vec<Goal>, ProductivityError> {
        Ok(load_goals(
            &self.connection,
            -1,
            Local::now().date_naive(),
            false,
        )?)
    }

    pub fn create_goal(&mut self, input: GoalInput) -> Result<(), ProductivityError> {
        let id = uuid(&input.id)?;
        let title = input.title.trim();
        let description = input.description.trim();
        let category = input.category.trim();
        let start = input
            .start_date
            .unwrap_or_else(|| Local::now().date_naive().to_string());
        goal_fields(
            title,
            description,
            category,
            &start,
            input.target_date.as_deref(),
        )?;
        if input.milestones.len() > 20
            || input
                .milestones
                .iter()
                .any(|label| !valid_text(label.trim(), 1, 160))
        {
            return Err(ProductivityError::Invalid(
                "Enter up to 20 milestones, each with 1–160 characters.",
            ));
        }
        let now = Utc::now().timestamp_millis();
        let transaction = self.connection.transaction()?;
        let inserted = transaction.execute(
            "INSERT INTO goals (id,title,description,category,status,progress,start_date,target_date,created_at,updated_at)
             SELECT ?1,?2,?3,?4,'not_started',0,?5,?6,?7,?7
             WHERE NOT EXISTS (SELECT 1 FROM goal_achievements WHERE goal_id = ?1)
             ON CONFLICT(id) DO NOTHING",
            params![id, title, description, category, start, input.target_date, now],
        )?;
        if inserted != 0 {
            let mut insert = transaction.prepare(
                "INSERT INTO goal_milestones (id, goal_id, label, position) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (position, label) in input.milestones.iter().enumerate() {
                insert.execute(params![
                    Uuid::new_v4().to_string(),
                    id,
                    label.trim(),
                    position
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn update_goal(&mut self, input: GoalUpdate) -> Result<(), ProductivityError> {
        let id = uuid(&input.id)?;
        let (title, description, category) = (
            input.title.trim(),
            input.description.trim(),
            input.category.trim(),
        );
        goal_fields(
            title,
            description,
            category,
            &input.start_date,
            input.target_date.as_deref(),
        )?;
        if input.progress > 100 {
            return Err(ProductivityError::Invalid(
                "Progress must be between 0 and 100.",
            ));
        }
        let (status, progress) = match input.status {
            GoalStatus::NotStarted => ("not_started", 0),
            GoalStatus::InProgress if input.progress == 100 => ("completed", 100),
            GoalStatus::InProgress => ("in_progress", input.progress),
            GoalStatus::Completed => ("completed", 100),
            GoalStatus::Archived => ("archived", input.progress),
        };
        let transaction = self.connection.transaction()?;
        if let Some(edit) = input.milestone_edit {
            edit_milestones(&transaction, &id, edit)?;
        }
        write_progress(
            &transaction,
            &id,
            status,
            progress,
            Utc::now().timestamp_millis(),
        )?;
        transaction.execute(
            "UPDATE goals SET title=?1, description=?2, category=?3, start_date=?4, target_date=?5 WHERE id=?6",
            params![title, description, category, input.start_date, input.target_date, id],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn delete_goal(&mut self, id: &str) -> Result<(), ProductivityError> {
        self.connection
            .execute("DELETE FROM goals WHERE id = ?1", [uuid(id)?])?;
        Ok(())
    }

    pub fn set_goal_progress(
        &mut self,
        goal_id: &str,
        milestone_id: Option<&str>,
        completed: bool,
    ) -> Result<(), ProductivityError> {
        let goal_id = uuid(goal_id)?;
        let now = Utc::now().timestamp_millis();
        let transaction = self.connection.transaction()?;
        let status: String = transaction
            .query_row(
                "SELECT status FROM goals WHERE id = ?1",
                [&goal_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(ProductivityError::Missing("This goal no longer exists."))?;
        if status == "archived" {
            return Err(ProductivityError::Invalid(
                "Restore this goal before updating milestones.",
            ));
        }
        let progress = if let Some(milestone_id) = milestone_id {
            let changed = transaction.execute(
                "UPDATE goal_milestones SET completed_at = CASE WHEN ?1 THEN coalesce(completed_at, ?2) END WHERE id = ?3 AND goal_id = ?4",
                params![completed, now, uuid(milestone_id)?, goal_id],
            )?;
            if changed == 0 {
                return Err(ProductivityError::Missing(
                    "This milestone no longer exists.",
                ));
            }
            transaction.query_row("SELECT 100 * count(completed_at) / count(*) FROM goal_milestones WHERE goal_id = ?1",
                [&goal_id], |row| row.get::<_, u8>(0))?
        } else {
            let has_milestones = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM goal_milestones WHERE goal_id = ?1)",
                [&goal_id],
                |row| row.get::<_, bool>(0),
            )?;
            if has_milestones {
                return Err(ProductivityError::Invalid(
                    "Update milestones or edit this goal’s progress.",
                ));
            }
            if completed {
                100
            } else {
                0
            }
        };
        write_progress(
            &transaction,
            &goal_id,
            if progress == 100 {
                "completed"
            } else {
                "in_progress"
            },
            progress,
            now,
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn goal_achievements(&self, id: &str) -> Result<Vec<i64>, ProductivityError> {
        let mut query = self.connection.prepare_cached("SELECT occurred_at FROM goal_achievements WHERE goal_id = ?1 ORDER BY occurred_at DESC, id DESC")?;
        let rows = query.query_map([uuid(id)?], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dashboard::Grain;

    fn input(id: &str, milestones: Vec<String>) -> GoalInput {
        GoalInput {
            id: id.into(),
            title: " Finish a project ".into(),
            description: "Make a plan".into(),
            target_date: Some("2025-01-15".into()),
            start_date: Some("2025-01-01".into()),
            category: String::new(),
            milestones,
        }
    }

    #[test]
    fn edits_progress_status_and_dates_and_records_transitions() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let id = Uuid::new_v4().to_string();
        storage.create_goal(input(&id, vec![])).unwrap();
        let edit = |status, progress| GoalUpdate {
            id: id.clone(),
            title: "Edited".into(),
            description: "Details".into(),
            category: "Home".into(),
            start_date: "2025-01-01".into(),
            target_date: Some("2025-01-15".into()),
            status,
            progress,
            milestone_edit: None,
        };
        storage
            .update_goal(edit(GoalStatus::InProgress, 35))
            .unwrap();
        let today = parse_local_date("2025-01-16").unwrap();
        let goals = load_goals(&storage.connection, 5, today, true).unwrap();
        assert_eq!(
            (
                &goals[0].title[..],
                &goals[0].category[..],
                goals[0].progress,
                goals[0].timing
            ),
            ("Edited", "Home", 35, Some("overdue"))
        );
        assert_eq!(
            load_goals(&storage.connection, 5, today - Days::new(5), true).unwrap()[0].timing,
            Some("upcoming")
        );
        storage
            .update_goal(edit(GoalStatus::Completed, 35))
            .unwrap();
        storage
            .update_goal(edit(GoalStatus::Archived, 100))
            .unwrap();
        assert!(load_goals(&storage.connection, 5, today, true)
            .unwrap()
            .is_empty());
        storage
            .update_goal(edit(GoalStatus::Completed, 100))
            .unwrap();
        assert_eq!(storage.goal_achievements(&id).unwrap().len(), 1);
        storage
            .update_goal(edit(GoalStatus::NotStarted, 20))
            .unwrap();
        assert_eq!(storage.list_goals().unwrap()[0].progress, 0);
        storage
            .update_goal(edit(GoalStatus::InProgress, 100))
            .unwrap();
        assert_eq!(storage.goal_achievements(&id).unwrap().len(), 2);
        storage.delete_goal(&id).unwrap();
        assert!(
            storage.list_goals().unwrap().is_empty()
                && storage.goal_achievements(&id).unwrap().len() == 2
        );
    }

    #[test]
    fn milestone_edit_is_atomic_preserves_completion_and_rejects_stale_or_unconfirmed_changes() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let id = Uuid::new_v4().to_string();
        storage
            .create_goal(input(&id, vec!["One".into(), "Two".into(), "Three".into()]))
            .unwrap();
        let goal = storage.list_goals().unwrap().remove(0);
        let ids: Vec<_> = goal.milestones.into_iter().map(|row| row.id).collect();
        storage.set_goal_progress(&id, Some(&ids[0]), true).unwrap();
        let current = storage.list_goals().unwrap().remove(0);
        let change = |revision, confirmed| GoalUpdate {
            id: id.clone(),
            title: "Updated".into(),
            description: String::new(),
            category: String::new(),
            start_date: "2025-01-01".into(),
            target_date: None,
            status: GoalStatus::InProgress,
            progress: 33,
            milestone_edit: Some(MilestoneEdit {
                expected_updated_at: revision,
                confirm_removal: confirmed,
                rows: vec![
                    MilestoneDraft {
                        id: Some(ids[2].clone()),
                        label: "Moved".into(),
                    },
                    MilestoneDraft {
                        id: Some(ids[0].clone()),
                        label: "Renamed".into(),
                    },
                    MilestoneDraft {
                        id: None,
                        label: "New".into(),
                    },
                ],
            }),
        };
        assert!(storage.update_goal(change(goal.updated_at, true)).is_err());
        assert!(storage
            .update_goal(change(current.updated_at, false))
            .is_err());
        assert_eq!(storage.list_goals().unwrap()[0].milestones[1].id, ids[1]);
        let mut invalid = change(current.updated_at, true);
        invalid.milestone_edit.as_mut().unwrap().rows[2].id = Some(ids[0].clone());
        assert!(storage.update_goal(invalid).is_err());

        storage
            .update_goal(change(current.updated_at, true))
            .unwrap();
        storage.close().unwrap();
        let storage = Storage::open(root.path()).unwrap();
        let result = storage.list_goals().unwrap().remove(0);
        assert_eq!(
            result
                .milestones
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            ["Moved", "Renamed", "New"]
        );
        assert_eq!(result.milestones[0].id, ids[2]);
        assert_eq!(result.milestones[1].id, ids[0]);
        assert!(result.milestones[1].completed && !result.milestones[2].completed);
        assert_eq!(result.progress, 33);
        assert!(storage.goal_achievements(&id).unwrap().is_empty());
    }

    #[test]
    fn goals_are_idempotent_and_progress_is_persisted_and_projected() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let id = Uuid::new_v4().to_string();
        for _ in 0..2 {
            storage
                .create_goal(input(&id, vec!["Outline".into(), "Finish".into()]))
                .unwrap();
        }
        let goals = storage.list_goals().unwrap();
        assert_eq!(goals.len(), 1);
        let goal = &goals[0];
        assert_eq!(goal.title, "Finish a project");
        assert_eq!(goal.milestones.len(), 2);
        assert!(matches!(
            storage.set_goal_progress(&id, None, true),
            Err(ProductivityError::Invalid(_))
        ));
        storage
            .set_goal_progress(&id, Some(&goal.milestones[0].id), true)
            .unwrap();
        let dashboard = storage
            .dashboard_overview("2025-01-01", "2025-01-01", Grain::Day)
            .unwrap();
        assert!(!dashboard.goals[0].completed);
        assert!(dashboard.goals[0].milestones[0].completed);
        storage
            .set_goal_progress(&id, Some(&goal.milestones[1].id), true)
            .unwrap();
        storage.close().unwrap();

        let mut storage = Storage::open(root.path()).unwrap();
        let goals = storage.list_goals().unwrap();
        assert!(goals[0].completed);
        assert_eq!(goals[0].target_date.as_deref(), Some("2025-01-15"));
        storage
            .set_goal_progress(&id, Some(&goal.milestones[0].id), false)
            .unwrap();
        assert!(!storage.list_goals().unwrap()[0].completed);
    }

    #[test]
    fn goals_validate_dates_and_milestone_ownership_and_support_manual_status() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let manual_id = Uuid::new_v4().to_string();
        let mut invalid = input(&manual_id, vec![]);
        invalid.target_date = Some("2025-02-29".into());
        assert!(matches!(
            storage.create_goal(invalid),
            Err(ProductivityError::Invalid(_))
        ));
        assert!(storage.list_goals().unwrap().is_empty());
        storage.create_goal(input(&manual_id, vec![])).unwrap();
        let milestone_goal = Uuid::new_v4().to_string();
        storage
            .create_goal(input(&milestone_goal, vec!["Plan".into()]))
            .unwrap();
        let goals = storage.list_goals().unwrap();
        let milestone = &goals
            .iter()
            .find(|goal| goal.id == milestone_goal)
            .unwrap()
            .milestones[0];
        assert!(matches!(
            storage.set_goal_progress(&manual_id, Some(&milestone.id), true),
            Err(ProductivityError::Missing(_))
        ));
        storage.set_goal_progress(&manual_id, None, true).unwrap();
        assert!(
            storage
                .list_goals()
                .unwrap()
                .iter()
                .find(|goal| goal.id == manual_id)
                .unwrap()
                .completed
        );
        storage.set_goal_progress(&manual_id, None, false).unwrap();
        assert!(
            !storage
                .list_goals()
                .unwrap()
                .iter()
                .find(|goal| goal.id == manual_id)
                .unwrap()
                .completed
        );
    }
}
