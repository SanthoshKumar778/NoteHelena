use crate::{
    local_date::parse_local_date, productivity_error::ProductivityError, storage::Storage,
};
use chrono::Utc;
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
    pub milestones: Vec<Milestone>,
}

pub(crate) fn load_goals(connection: &Connection, limit: i64) -> rusqlite::Result<Vec<Goal>> {
    let mut query = connection.prepare_cached(
        "WITH selected AS (
            SELECT id, title, description, target_date, status, updated_at
            FROM goals ORDER BY status, updated_at DESC, id LIMIT ?1
         )
         SELECT g.id, g.title, g.description, g.target_date, g.status = 'completed',
                m.id, m.label, m.completed_at IS NOT NULL
         FROM selected g LEFT JOIN goal_milestones m ON m.goal_id = g.id
         ORDER BY g.status, g.updated_at DESC, g.id, m.position",
    )?;
    let mut rows = query.query([limit])?;
    let mut goals: Vec<Goal> = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        if goals.last().is_none_or(|goal| goal.id != id) {
            goals.push(Goal {
                id,
                title: row.get(1)?,
                description: row.get(2)?,
                target_date: row.get(3)?,
                completed: row.get(4)?,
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

pub(crate) fn completed_goal_times(connection: &Connection) -> rusqlite::Result<Vec<i64>> {
    let mut query = connection.prepare_cached(
        "SELECT coalesce(max(m.completed_at), g.updated_at)
         FROM goals g LEFT JOIN goal_milestones m ON m.goal_id = g.id
         WHERE g.status = 'completed'
         GROUP BY g.id",
    )?;
    let rows = query.query_map([], |row| row.get(0))?;
    rows.collect()
}

fn uuid(value: &str) -> Result<String, ProductivityError> {
    Uuid::parse_str(value)
        .map(|uuid| uuid.to_string())
        .map_err(|_| ProductivityError::Invalid("Invalid goal or milestone ID."))
}

fn valid_text(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.chars().count()) && !value.contains('\0')
}

impl Storage {
    pub fn list_goals(&self) -> Result<Vec<Goal>, ProductivityError> {
        Ok(load_goals(&self.connection, -1)?)
    }

    pub fn create_goal(&mut self, input: GoalInput) -> Result<(), ProductivityError> {
        let id = uuid(&input.id)?;
        let title = input.title.trim();
        let description = input.description.trim();
        if !valid_text(title, 1, 160) || !valid_text(description, 0, 2000) {
            return Err(ProductivityError::Invalid(
                "Use a goal title of 1–160 characters and a description of up to 2,000 characters.",
            ));
        }
        if input
            .target_date
            .as_deref()
            .is_some_and(|date| parse_local_date(date).is_none())
        {
            return Err(ProductivityError::Invalid("Enter a valid target date."));
        }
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
            "INSERT INTO goals (id, title, description, status, target_date, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'active', ?4, ?5, ?5) ON CONFLICT(id) DO NOTHING",
            params![id, title, description, input.target_date, now],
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

    pub fn set_goal_progress(
        &mut self,
        goal_id: &str,
        milestone_id: Option<&str>,
        completed: bool,
    ) -> Result<(), ProductivityError> {
        let goal_id = uuid(goal_id)?;
        let now = Utc::now().timestamp_millis();
        let transaction = self.connection.transaction()?;
        let finished = if let Some(milestone_id) = milestone_id {
            let changed = transaction.execute(
                "UPDATE goal_milestones SET completed_at = ?1 WHERE id = ?2 AND goal_id = ?3",
                params![completed.then_some(now), uuid(milestone_id)?, goal_id],
            )?;
            if changed == 0 {
                return Err(ProductivityError::Missing(
                    "This milestone no longer exists.",
                ));
            }
            !transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM goal_milestones WHERE goal_id = ?1 AND completed_at IS NULL)",
                [&goal_id], |row| row.get::<_, bool>(0),
            )?
        } else {
            let with_milestones = transaction
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM goal_milestones WHERE goal_id = goals.id)
                 FROM goals WHERE id = ?1",
                    [&goal_id],
                    |row| row.get::<_, bool>(0),
                )
                .optional()?
                .ok_or(ProductivityError::Missing("This goal no longer exists."))?;
            if with_milestones {
                return Err(ProductivityError::Invalid(
                    "Update the milestones to change this goal’s progress.",
                ));
            }
            completed
        };
        transaction.execute(
            "UPDATE goals SET status = ?1, updated_at = max(updated_at, ?2) WHERE id = ?3",
            params![if finished { "completed" } else { "active" }, now, goal_id],
        )?;
        transaction.commit()?;
        Ok(())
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
            milestones,
        }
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
