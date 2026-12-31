use crate::{
    goals::{load_goals, Goal},
    journal::time_label,
    local_date::parse_local_date,
    productivity_error::ProductivityError,
    storage::Storage,
};
use chrono::{Datelike, Days, Months, NaiveDate};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grain {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Copy)]
pub(crate) struct Range {
    pub(crate) start: NaiveDate,
    pub(crate) end: NaiveDate,
}

impl Grain {
    pub(crate) fn period(&self, date: NaiveDate) -> Range {
        let (start, end) = match self {
            Self::Day => (date, date.succ_opt().unwrap()),
            Self::Week => {
                let start = date - Days::new(date.weekday().num_days_from_sunday().into());
                (start, start + Days::new(7))
            }
            Self::Month => {
                let start = date.with_day(1).unwrap();
                (start, start + Months::new(1))
            }
            Self::Year => (
                NaiveDate::from_ymd_opt(date.year(), 1, 1).unwrap(),
                NaiveDate::from_ymd_opt(date.year() + 1, 1, 1).unwrap(),
            ),
        };
        Range { start, end }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub completed: u64,
    pub pending: u64,
}

impl Counts {
    fn read(row: &Row<'_>, index: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            completed: row.get(index)?,
            pending: row.get(index + 1)?,
        })
    }
}

pub(crate) fn sum(values: impl Iterator<Item = Counts>) -> Counts {
    values.fold(Counts::default(), |a, b| Counts {
        completed: a.completed + b.completed,
        pending: a.pending + b.pending,
    })
}

#[derive(Debug, Serialize)]
pub struct DayCounts {
    pub date: String,
    pub counts: Counts,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub start: String,
    pub last_day: String,
    pub counts: Counts,
    pub days: Vec<DayCounts>,
}

#[derive(Debug, Serialize)]
pub struct CategoryCounts {
    pub category: String,
    pub counts: Counts,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardOverview {
    pub today: Counts,
    pub this_week: Counts,
    pub this_month: Counts,
    pub all_time: Counts,
    pub current: Period,
    pub previous: Period,
    pub categories: Vec<CategoryCounts>,
    pub today_activities: Vec<ActivityPreview>,
    pub recent_activities: Vec<ActivityPreview>,
    pub goals: Vec<Goal>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityPreview {
    id: String,
    pub(crate) title: String,
    date: String,
    category: String,
    completed: bool,
    start_time: String,
    end_time: String,
}

const PREVIEW_FIELDS: &str = "id,title,activity_date,category,completed,start_at,end_at,time_zone";

fn read_preview(row: &rusqlite::Row<'_>) -> rusqlite::Result<ActivityPreview> {
    let zone: Option<String> = row.get(7)?;
    Ok(ActivityPreview {
        id: row.get(0)?,
        title: row.get(1)?,
        date: row.get(2)?,
        category: row.get(3)?,
        completed: row.get(4)?,
        start_time: time_label(row, 5, zone.as_deref())?,
        end_time: time_label(row, 6, zone.as_deref())?,
    })
}

const COUNTS: &str = "COUNT(*) FILTER (WHERE completed = 1), COUNT(*) FILTER (WHERE completed = 0)";

pub(crate) fn daily_counts(
    connection: &Connection,
    range: Range,
) -> rusqlite::Result<BTreeMap<NaiveDate, Counts>> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT activity_date, {COUNTS} FROM calendar_events
         WHERE activity_date >= ?1 AND activity_date < ?2 GROUP BY activity_date",
    ))?;
    let rows = statement.query_map(
        params![range.start.to_string(), range.end.to_string()],
        |row| {
            let date: String = row.get(0)?;
            let date = parse_local_date(&date).ok_or(rusqlite::Error::InvalidQuery)?;
            Ok((date, Counts::read(row, 1)?))
        },
    )?;
    rows.collect()
}

fn period(connection: &Connection, range: Range) -> rusqlite::Result<Period> {
    let counts = daily_counts(connection, range)?;
    let days = range
        .start
        .iter_days()
        .take_while(|day| *day < range.end)
        .map(|day| DayCounts {
            counts: counts.get(&day).copied().unwrap_or_default(),
            date: day.to_string(),
        })
        .collect();
    Ok(Period {
        start: range.start.to_string(),
        last_day: range.end.pred_opt().unwrap().to_string(),
        counts: sum(counts.into_values()),
        days,
    })
}

pub(crate) fn category_counts(
    connection: &Connection,
    range: Range,
) -> rusqlite::Result<Vec<CategoryCounts>> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT category, {COUNTS} FROM calendar_events
         WHERE activity_date >= ?1 AND activity_date < ?2
         GROUP BY category ORDER BY COUNT(*) DESC, category COLLATE NOCASE, category",
    ))?;
    let rows = statement.query_map(
        params![range.start.to_string(), range.end.to_string()],
        |row| {
            Ok(CategoryCounts {
                category: row.get(0)?,
                counts: Counts::read(row, 1)?,
            })
        },
    )?;
    rows.collect()
}

fn dashboard_date(value: &str) -> Result<NaiveDate, ProductivityError> {
    parse_local_date(value)
        .filter(|date| (2..=9998).contains(&date.year()))
        .ok_or(ProductivityError::Invalid(
            "Choose a dashboard date between years 2 and 9998.",
        ))
}

pub(crate) fn comparison_ranges(
    today: NaiveDate,
    anchor: NaiveDate,
    grain: Grain,
) -> (Range, Range) {
    let mut current = grain.period(anchor);
    let mut previous = grain.period(current.start.pred_opt().unwrap());
    let tomorrow = today.succ_opt().unwrap();
    if current.end > tomorrow {
        current.end = tomorrow;
        previous.end = previous
            .end
            .min(previous.start + (current.end - current.start));
    }
    (current, previous)
}

impl Storage {
    pub fn dashboard_overview(
        &self,
        today: &str,
        anchor: &str,
        grain: Grain,
    ) -> Result<DashboardOverview, ProductivityError> {
        let today_date = dashboard_date(today)?;
        let anchor = dashboard_date(anchor)?;
        if anchor > today_date {
            return Err(ProductivityError::Invalid(
                "Choose a dashboard date on or before today.",
            ));
        }
        let tomorrow = today_date.succ_opt().unwrap();
        let week = Grain::Week.period(today_date);
        let month = Grain::Month.period(today_date);
        let (current, previous) = comparison_ranges(today_date, anchor, grain);

        let connection = self.connection.unchecked_transaction()?;
        let recent_counts = daily_counts(
            &connection,
            Range {
                start: week.start.min(month.start),
                end: tomorrow,
            },
        )?;
        let today_counts = recent_counts.get(&today_date).copied().unwrap_or_default();
        let this_week = sum(recent_counts.range(week.start..).map(|(_, counts)| *counts));
        let this_month = sum(recent_counts
            .range(month.start..)
            .map(|(_, counts)| *counts));
        let all_time = connection.query_row(
            &format!("SELECT {COUNTS} FROM calendar_events"),
            [],
            |row| Counts::read(row, 0),
        )?;
        let today_activities = connection
            .prepare_cached(&format!(
                "SELECT {PREVIEW_FIELDS} FROM calendar_events WHERE activity_date = ?1
             ORDER BY start_at, created_at, id LIMIT 6",
            ))?
            .query_map([today], read_preview)?
            .collect::<rusqlite::Result<_>>()?;
        let recent_activities = connection
            .prepare_cached(&format!(
                "SELECT {PREVIEW_FIELDS} FROM calendar_events WHERE activity_date <= ?1
             ORDER BY activity_date DESC, start_at DESC, created_at DESC, id DESC LIMIT 6",
            ))?
            .query_map([today], read_preview)?
            .collect::<rusqlite::Result<_>>()?;

        let result = DashboardOverview {
            today: today_counts,
            this_week,
            this_month,
            all_time,
            current: period(&connection, current)?,
            previous: period(&connection, previous)?,
            categories: category_counts(&connection, current)?,
            today_activities,
            recent_activities,
            goals: load_goals(&connection, 5, today_date, true)?,
        };
        connection.commit()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::ActivityInput;
    use uuid::Uuid;

    fn activity(date: &str, category: &str, completed: bool) -> ActivityInput {
        ActivityInput {
            id: Uuid::new_v4().to_string(),
            title: "Journal record".into(),
            description: String::new(),
            date: date.into(),
            category: category.into(),
            start_time: String::new(),
            end_time: String::new(),
            time_zone: "UTC".into(),
            completed,
        }
    }

    #[test]
    fn aggregates_real_records_by_date_category_and_completion() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        for (date, category, completed) in [
            ("2024-01-31", "Work", true),
            ("2024-02-25", "Work", true),
            ("2024-02-29", "", false),
            ("2024-03-01", "Work", false),
            ("2024-03-01", "Home", true),
            ("2024-03-02", "Home", false),
        ] {
            storage
                .save_activity(activity(date, category, completed), None)
                .unwrap();
        }

        let overview = storage
            .dashboard_overview("2024-03-01", "2024-03-01", Grain::Week)
            .unwrap();
        assert_eq!(
            overview.today,
            Counts {
                completed: 1,
                pending: 1
            }
        );
        assert_eq!(
            overview.this_week,
            Counts {
                completed: 2,
                pending: 2
            }
        );
        assert_eq!(overview.this_month, overview.today);
        assert_eq!(
            overview.all_time,
            Counts {
                completed: 3,
                pending: 3
            }
        );
        assert_eq!(overview.current.counts, overview.this_week);
        assert_eq!(overview.current.start, "2024-02-25");
        assert_eq!(overview.current.last_day, "2024-03-01");
        assert_eq!(overview.previous.last_day, "2024-02-23");
        assert_eq!(overview.current.days.len(), 6);
        assert_eq!(overview.current.days[1].counts, Counts::default());
        assert_eq!(
            overview
                .categories
                .iter()
                .map(|category| category.category.as_str())
                .collect::<Vec<_>>(),
            ["Work", "", "Home"]
        );
        assert_eq!(
            overview.categories[0].counts,
            Counts {
                completed: 1,
                pending: 1
            }
        );
        assert_eq!(overview.today_activities.len(), 2);
        assert_eq!(overview.recent_activities.len(), 5);

        let month = storage
            .dashboard_overview("2024-03-01", "2024-02-29", Grain::Month)
            .unwrap();
        assert_eq!(month.current.last_day, "2024-02-29");
        assert_eq!(month.current.days.len(), 29);
        assert_eq!(month.previous.days.len(), 31);
        assert_eq!(month.previous.counts.completed, 1);
        assert_eq!(
            month.current.counts,
            Counts {
                completed: 1,
                pending: 1
            }
        );
        let today = storage
            .dashboard_overview("2024-03-01", "2024-03-01", Grain::Day)
            .unwrap();
        assert_eq!(today.current.counts, overview.today);
        assert_eq!(today.previous.start, "2024-02-29");
        assert_eq!(today.previous.counts.pending, 1);
    }

    #[test]
    fn overview_reflects_creates_edits_moves_and_deletes() {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::open(root.path()).unwrap();
        let date = "2025-01-01";
        let mut entry = activity(date, "Work", false);
        let id = entry.id.clone();
        let saved = storage.save_activity(entry, None).unwrap();
        let first = storage.dashboard_overview(date, date, Grain::Week).unwrap();
        assert_eq!(first.today.pending, 1);
        assert_eq!(first.current.start, "2024-12-29");

        entry = activity("2024-12-31", "Home", true);
        entry.id = id.clone();
        storage
            .save_activity(entry, Some(saved.updated_at))
            .unwrap();
        let updated = storage.dashboard_overview(date, date, Grain::Week).unwrap();
        assert_eq!(updated.today, Counts::default());
        assert_eq!(
            updated.this_week,
            Counts {
                completed: 1,
                pending: 0
            }
        );
        assert_eq!(updated.this_month, Counts::default());
        assert_eq!(updated.categories[0].category, "Home");

        storage.delete_activity(&id).unwrap();
        let empty = storage.dashboard_overview(date, date, Grain::Week).unwrap();
        assert_eq!(empty.all_time, Counts::default());
        assert!(empty.categories.is_empty());
        assert!(empty.recent_activities.is_empty());
        assert!(empty.goals.is_empty());
    }

    #[test]
    fn validates_input_and_returns_database_errors_instead_of_empty_data() {
        let root = tempfile::tempdir().unwrap();
        let storage = Storage::open(root.path()).unwrap();
        for anchor in ["invalid", "2025-02-29", "2025-03-02", "0001-01-01"] {
            assert!(matches!(
                storage.dashboard_overview("2025-03-01", anchor, Grain::Day),
                Err(ProductivityError::Invalid(_))
            ));
        }
        assert!(matches!(
            storage.dashboard_overview("invalid", "2025-03-01", Grain::Day),
            Err(ProductivityError::Invalid(_))
        ));
        storage.connection.execute("DROP TABLE goals", []).unwrap();
        assert!(matches!(
            storage.dashboard_overview("2025-03-01", "2025-03-01", Grain::Day),
            Err(ProductivityError::Database(_))
        ));
    }
}
