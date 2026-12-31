use super::*;
use crate::{goals::GoalInput, journal::ActivityInput};
use std::{fs, path::Path};
use uuid::Uuid;

fn record(storage: &mut Storage, date: &str, category: &str, completed: bool) {
    storage
        .save_activity(
            ActivityInput {
                id: Uuid::new_v4().to_string(),
                title: "Journal entry".into(),
                description: String::new(),
                date: date.into(),
                category: category.into(),
                start_time: String::new(),
                end_time: String::new(),
                time_zone: "UTC".into(),
                completed,
            },
            None,
        )
        .unwrap();
}

fn preset(today: &str, anchor: &str, grain: Grain) -> ReportRequest {
    ReportRequest {
        today: today.into(),
        time_zone: "UTC".into(),
        selection: Selection::Preset {
            anchor: anchor.into(),
            grain,
        },
    }
}

fn custom(today: &str, start: &str, end: &str) -> ReportRequest {
    ReportRequest {
        today: today.into(),
        time_zone: "UTC".into(),
        selection: Selection::Custom {
            start: start.into(),
            end: end.into(),
        },
    }
}

#[test]
fn custom_windows_aggregate_actual_records_across_leap_day_and_month_boundary() {
    let root = tempfile::tempdir().unwrap();
    let mut storage = Storage::open(root.path()).unwrap();
    for (date, category, completed) in [
        ("2024-02-25", "Personal", true),
        ("2024-02-28", "Work", true),
        ("2024-02-29", "Work", false),
        ("2024-03-01", "", true),
        ("2024-03-01", "Work", true),
        ("2024-03-03", "Work", false),
    ] {
        record(&mut storage, date, category, completed);
    }
    let request = custom("2024-03-04", "2024-02-28", "2024-03-02");
    let report = storage.activity_report(&request).unwrap();
    assert_eq!(
        report.current.counts,
        Counts {
            completed: 3,
            pending: 1
        }
    );
    assert_eq!(
        report.previous.counts,
        Counts {
            completed: 1,
            pending: 0
        }
    );
    assert_eq!(report.previous.start, "2024-02-24");
    assert_eq!(report.previous.last_day, "2024-02-27");
    assert_eq!(report.current.days, 4);
    assert_eq!(report.current.active_days, 3);
    assert_eq!(report.current.longest_streak, 3);
    assert_eq!(report.current.completion_rate, Some(75.0));
    assert_eq!(report.trend.len(), 4);
    assert_eq!(report.trend[1].start, "2024-02-29");
    assert_eq!(report.trend[3].counts, Counts::default());
    assert_eq!(report.categories[0].category, "Work");
    assert_eq!(
        report.categories[0].counts,
        Counts {
            completed: 2,
            pending: 1
        }
    );
    assert_eq!(report.productive_days[0].date, "2024-03-01");
    assert_eq!(report.productive_days[0].counts.completed, 2);
    assert_eq!(report.weekdays[5].counts.completed, 2);
    assert_eq!(report.weekdays[5].occurrences, 1);
    assert_eq!(report.weekdays[0].occurrences, 0);
    assert_eq!(report.weekly.len(), 1);
    assert_eq!(report.monthly[0].last_day, "2024-02-29");
    assert_eq!(report.monthly[1].start, "2024-03-01");
    assert_eq!(report.monthly[1].last_day, "2024-03-02");
}

#[test]
fn preset_periods_adjust_at_new_year_and_compare_elapsed_days() {
    let root = tempfile::tempdir().unwrap();
    let mut storage = Storage::open(root.path()).unwrap();
    for date in [
        "2023-12-31",
        "2024-01-01",
        "2024-01-02",
        "2024-02-29",
        "2024-12-31",
        "2025-01-01",
        "2025-01-02",
    ] {
        record(&mut storage, date, "Work", true);
    }
    let day = storage
        .activity_report(&preset("2025-01-01", "2025-01-01", Grain::Day))
        .unwrap();
    assert_eq!(day.previous.start, "2024-12-31");
    assert_eq!(day.current.counts.completed, 1);
    let week = storage
        .activity_report(&preset("2025-01-01", "2025-01-01", Grain::Week))
        .unwrap();
    assert_eq!(week.current.start, "2024-12-29");
    assert_eq!(week.current.last_day, "2025-01-01");
    assert_eq!(week.previous.days, 4);
    assert_eq!(week.current.counts.completed, 2);
    let month = storage
        .activity_report(&preset("2025-01-01", "2024-02-03", Grain::Month))
        .unwrap();
    assert_eq!(month.current.days, 29);
    assert_eq!(month.previous.days, 31);
    assert_eq!(month.current.counts.completed, 1);
    let year = storage
        .activity_report(&preset("2025-01-01", "2024-07-01", Grain::Year))
        .unwrap();
    assert_eq!(year.current.days, 366);
    assert_eq!(year.trend.len(), 12);
    assert_eq!(year.current.counts.completed, 4);
    let current_year = storage
        .activity_report(&preset("2025-01-01", "2025-01-01", Grain::Year))
        .unwrap();
    assert_eq!(current_year.previous.last_day, "2024-01-01");
    assert_eq!(current_year.previous.counts.completed, 1);
    assert_eq!(current_year.current.counts.completed, 1);
    let long = storage
        .activity_report(&custom("2025-01-01", "1900-01-01", "2025-01-01"))
        .unwrap();
    assert!(long.trend.len() <= 40);
    assert_eq!(long.current.counts.completed, 6);
    assert_eq!(
        sum(long.trend.iter().map(|point| point.counts)),
        long.current.counts
    );
}

#[test]
fn goal_achievements_use_local_completion_dates_and_survive_reopening() {
    let root = tempfile::tempdir().unwrap();
    let mut storage = Storage::open(root.path()).unwrap();
    let goal = Uuid::new_v4().to_string();
    storage
        .create_goal(GoalInput {
            id: goal.clone(),
            title: "Complete a review".into(),
            description: String::new(),
            target_date: None,
            start_date: None,
            category: String::new(),
            milestones: vec!["Draft".into()],
        })
        .unwrap();
    let milestone = storage.list_goals().unwrap()[0].milestones[0].id.clone();
    storage
        .set_goal_progress(&goal, Some(&milestone), true)
        .unwrap();
    // 01:30 UTC falls on the previous civil date in Vancouver.
    let timestamp = DateTime::parse_from_rfc3339("2024-03-01T01:30:00+00:00")
        .unwrap()
        .timestamp_millis();
    storage
        .connection
        .execute(
            "UPDATE goal_achievements SET occurred_at = ?1 WHERE goal_id = ?2",
            rusqlite::params![timestamp, goal],
        )
        .unwrap();

    let mut request = custom("2024-03-02", "2024-02-29", "2024-02-29");
    request.time_zone = "America/Vancouver".into();
    let report = storage.activity_report(&request).unwrap();
    assert_eq!(report.goal_completion_events, 1);
    assert_eq!(report.trend[0].goal_completion_events, 1);
    assert!(report.goals[0].completed);
    request.time_zone = "UTC".into();
    assert_eq!(
        storage
            .activity_report(&request)
            .unwrap()
            .goal_completion_events,
        0
    );
    storage
        .set_goal_progress(&goal, Some(&milestone), false)
        .unwrap();
    request.time_zone = "America/Vancouver".into();
    assert_eq!(
        storage
            .activity_report(&request)
            .unwrap()
            .goal_completion_events,
        1
    );
}

#[test]
fn reports_count_distinct_goal_identities_separately_from_events_after_deletion() {
    let root = tempfile::tempdir().unwrap();
    let mut storage = Storage::open(root.path()).unwrap();
    let id = Uuid::new_v4().to_string();
    let second = Uuid::new_v4().to_string();
    let new_goal = |id: &str| GoalInput {
        id: id.into(),
        title: "Plan".into(),
        description: String::new(),
        target_date: None,
        start_date: None,
        category: String::new(),
        milestones: vec![],
    };
    for id in [&id, &second] {
        storage.create_goal(new_goal(id)).unwrap();
        storage.set_goal_progress(id, None, true).unwrap();
    }
    storage.set_goal_progress(&id, None, false).unwrap();
    storage.set_goal_progress(&id, None, true).unwrap();
    let boundary = |date: &str| {
        DateTime::parse_from_rfc3339(date)
            .unwrap()
            .timestamp_millis()
    };
    for (key, timestamp) in [
        (1, "2024-02-29T08:00:00Z"),
        (2, "2024-03-01T08:00:00Z"),
        (3, "2024-03-01T07:59:59Z"),
    ] {
        storage
            .connection
            .execute(
                "UPDATE goal_achievements SET occurred_at=?1 WHERE id=?2",
                rusqlite::params![boundary(timestamp), key],
            )
            .unwrap();
    }
    storage.delete_goal(&id).unwrap();
    storage.create_goal(new_goal(&id)).unwrap();
    assert_eq!(storage.list_goals().unwrap().len(), 1);
    let mut request = custom("2024-03-02", "2024-02-29", "2024-02-29");
    request.time_zone = "America/Vancouver".into();
    let report = storage.activity_report(&request).unwrap();
    assert_eq!(
        (
            report.goal_completion_events,
            report.distinct_completed_goals
        ),
        (2, 1)
    );
    assert_eq!(report.trend[0].goal_completion_events, 2);
    let csv = fs::read_to_string(storage.export_activity_report(&request).unwrap()).unwrap();
    assert!(csv.contains("\"Goal completion events\",\"2\""));
    assert!(csv.contains("\"Distinct goals completed\",\"1\""));

    request.selection = Selection::Custom {
        start: "2024-02-29".into(),
        end: "2024-03-01".into(),
    };
    let report = storage.activity_report(&request).unwrap();
    assert_eq!(
        (
            report.goal_completion_events,
            report.distinct_completed_goals
        ),
        (3, 2)
    );
    let large = storage
        .activity_report(&custom("9998-12-31", "0002-01-01", "9998-12-31"))
        .unwrap();
    assert_eq!(
        (large.goal_completion_events, large.distinct_completed_goals),
        (3, 2)
    );
    assert!(large.trend.len() <= 40);
    assert_eq!(large.trend[0].start, "0002-01-01");
    assert_eq!(large.trend.last().unwrap().last_day, "9998-12-31");
}

#[test]
fn invalid_ranges_and_database_errors_are_reported() {
    let root = tempfile::tempdir().unwrap();
    let storage = Storage::open(root.path()).unwrap();
    for request in [
        custom("2025-03-15", "2025-02-29", "2025-03-01"),
        custom("2025-03-15", "2025-03-02", "2025-03-01"),
        custom("2025-03-15", "2025-03-15", "2025-03-16"),
        preset("2025-03-15", "2025-03-16", Grain::Year),
    ] {
        assert!(matches!(
            storage.activity_report(&request),
            Err(ProductivityError::Invalid(_))
        ));
    }
    let mut request = preset("2025-03-15", "2025-03-15", Grain::Week);
    request.time_zone = "invalid".into();
    assert!(matches!(
        storage.activity_report(&request),
        Err(ProductivityError::Invalid(_))
    ));
    request.time_zone = "UTC".into();
    storage
        .connection
        .execute("DROP TABLE calendar_events", [])
        .unwrap();
    assert!(matches!(
        storage.activity_report(&request),
        Err(ProductivityError::Database(_))
    ));
}

#[test]
fn csv_exports_empty_and_populated_reports_safely_without_overwriting() {
    let root = tempfile::tempdir().unwrap();
    let mut storage = Storage::open(root.path()).unwrap();
    let request = custom("2024-03-01", "2024-02-29", "2024-03-01");
    let empty = storage.activity_report(&request).unwrap();
    assert!(empty.categories.is_empty());
    assert!(empty.weekly.is_empty());
    assert_eq!(empty.current.completion_rate, None);
    assert_eq!(empty.current.active_days, 0);
    let empty_path = storage.export_activity_report(&request).unwrap();
    let empty_csv = fs::read_to_string(&empty_path).unwrap();
    assert!(empty_csv.contains("\"Selected period\",\"0\",\"0\",\"0\",\"\""));

    record(
        &mut storage,
        "2024-02-29",
        "=category, \"quoted\"\nline",
        true,
    );
    record(&mut storage, "2024-03-01", "Focus", false);
    let path = storage.export_activity_report(&request).unwrap();
    assert_ne!(path, empty_path);
    assert!(Path::new(&path).starts_with(root.path().join("exports")));
    let contents = fs::read_to_string(&path).unwrap();
    assert!(contents.starts_with("\u{feff}\"Section\",\"From\",\"Through\""));
    assert!(contents.contains("\"Selected period\",\"2\",\"1\",\"1\",\"50.00\"\r\n"));
    assert!(contents.contains("\"'=category, \"\"quoted\"\"\nline\""));
    assert!(contents.contains("\"Weekly\""));
    assert!(contents.contains("\"Monthly\""));
    assert_eq!(fs::read_to_string(empty_path).unwrap(), empty_csv);
    assert_eq!(fs::read_dir(&storage.exports).unwrap().count(), 2);
}

#[test]
fn export_failure_is_distinct_from_empty_data() {
    let root = tempfile::tempdir().unwrap();
    let storage = Storage::open(root.path()).unwrap();
    fs::remove_dir(&storage.exports).unwrap();
    fs::write(&storage.exports, "Existing file").unwrap();
    let request = preset("2025-01-01", "2025-01-01", Grain::Day);
    assert!(matches!(
        storage.export_activity_report(&request),
        Err(ProductivityError::Export(_))
    ));
    assert_eq!(
        fs::read_to_string(&storage.exports).unwrap(),
        "Existing file"
    );
    assert_eq!(
        storage.activity_report(&request).unwrap().current.counts,
        Counts::default()
    );
}
