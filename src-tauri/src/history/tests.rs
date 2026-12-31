use super::*;
use std::{collections::HashSet, fs, time::Instant};
use uuid::Uuid;

fn activity(date: &str, title: &str) -> ActivityInput {
    ActivityInput {
        id: Uuid::new_v4().to_string(),
        title: title.into(),
        description: String::new(),
        date: date.into(),
        category: "Personal".into(),
        start_time: String::new(),
        end_time: String::new(),
        time_zone: "UTC".into(),
        completed: false,
    }
}

fn filter(search: &str) -> HistoryFilter {
    HistoryFilter {
        search: search.into(),
        start: None,
        end: None,
        category: None,
        completed: None,
        tag_ids: vec![],
        sort: Sort::Newest,
        cursor: None,
    }
}

fn titles(storage: &Storage, filter: HistoryFilter) -> Vec<String> {
    storage
        .search_history(filter)
        .unwrap()
        .records
        .into_iter()
        .map(|record| record.activity.title)
        .collect()
}

fn save_tag(storage: &mut Storage, name: &str) -> String {
    let id = Uuid::new_v4().to_string();
    storage
        .save_tag(
            TagInput {
                id: id.clone(),
                name: name.into(),
            },
            true,
        )
        .unwrap();
    id
}

fn assert_index_integrity(storage: &Storage) {
    storage
        .connection
        .execute(
            "INSERT INTO activity_fts(activity_fts,rank) VALUES ('integrity-check',1)",
            [],
        )
        .unwrap();
    assert!(!storage
        .connection
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .exists([])
        .unwrap());
}

#[test]
fn combines_text_category_status_inclusive_dates_and_all_selected_tags() {
    let root = tempfile::tempdir().unwrap();
    let mut storage = Storage::open(root.path()).unwrap();
    let planning = save_tag(&mut storage, "Planning");
    let focus = save_tag(&mut storage, "Focus");
    let mut expected = vec![];

    for (date, description, category, completed, both_tags) in [
        ("2023-02-28", "Résumé + café", "Writing", true, true),
        ("2024-02-28", "Résumé + café", "Writing", true, true),
        ("2024-02-29", "Résumé + café", "Writing", true, true),
        ("2024-03-01", "Résumé + café", "Writing", true, true),
        ("2024-03-02", "Résumé + café", "Writing", true, true),
        ("2024-02-29", "Résumé + café", "Work", true, true),
        ("2024-02-29", "Résumé + café", "Writing", false, true),
        ("2024-02-29", "Résumé + café", "Writing", true, false),
    ] {
        let title = format!("Review {date}");
        let mut input = activity(date, &title);
        input.description = description.into();
        input.category = category.into();
        input.completed = completed;
        let mut tags = vec![planning.clone()];
        if both_tags {
            tags.push(focus.clone());
        }
        let saved = storage
            .save_activity(
                ActivityInput {
                    id: input.id.clone(),
                    ..activity(date, &title)
                },
                None,
            )
            .unwrap();
        storage
            .save_history_activity(input, tags, saved.updated_at)
            .unwrap();
        if ("2024-02-29"..="2024-03-01").contains(&date)
            && category == "Writing"
            && completed
            && both_tags
        {
            expected.insert(0, title);
        }
    }

    assert_eq!(titles(&storage, filter("  ")).len(), 8);
    assert_eq!(titles(&storage, filter("resume+caf reVie")).len(), 8);
    assert_eq!(titles(&storage, filter("WRITING planning focus")).len(), 6);
    assert!(titles(&storage, filter(r#""*-- OR 'nonexistent'"#)).is_empty());
    assert!(titles(&storage, filter("!?\t")).is_empty());
    assert_eq!(
        titles(
            &storage,
            HistoryFilter {
                start: Some("2024-02-29".into()),
                end: Some("2024-03-01".into()),
                category: Some("Writing".into()),
                completed: Some(true),
                tag_ids: vec![planning, focus],
                ..filter("resume")
            }
        ),
        expected
    );
    assert_eq!(
        storage.history_options().unwrap().categories,
        ["Work", "Writing"]
    );
    assert_index_integrity(&storage);
}

#[test]
fn synchronizes_journal_updates_tag_renames_and_cascades_and_persists_on_restart() {
    let root = tempfile::tempdir().unwrap();
    let mut storage = Storage::open(root.path()).unwrap();
    let tag = save_tag(&mut storage, "  Été  ");
    let secondary = save_tag(&mut storage, "Secondary");
    assert!(matches!(
        storage.save_tag(
            TagInput {
                id: Uuid::new_v4().to_string(),
                name: "ÉTÉ".into()
            },
            true
        ),
        Err(JournalError::Invalid(_))
    ));
    assert!(matches!(
        storage.save_tag(
            TagInput {
                id: secondary.clone(),
                name: "été".into()
            },
            false
        ),
        Err(JournalError::Invalid(_))
    ));
    let source = activity("2021-12-31", "Original");
    let id = source.id.clone();
    let saved = storage.save_activity(source, None).unwrap();
    let edit = |title| ActivityInput {
        id: id.clone(),
        ..activity("2021-12-31", title)
    };
    assert!(matches!(
        storage.save_history_activity(
            edit("Rollback"),
            vec![tag.clone(), Uuid::new_v4().to_string()],
            saved.updated_at
        ),
        Err(JournalError::Invalid(_))
    ));
    assert!(titles(&storage, filter("rollback")).is_empty());
    assert!(titles(&storage, filter("ete")).is_empty());
    let updated = storage
        .save_history_activity(
            edit("Retitled"),
            vec![tag.clone(), secondary.clone(), tag.clone()],
            saved.updated_at,
        )
        .unwrap();
    assert_eq!(titles(&storage, filter("ete secondary")), ["Retitled"]);
    assert!(titles(&storage, filter("original")).is_empty());
    assert!(matches!(
        storage.save_history_activity(edit("Stale"), vec![], saved.updated_at),
        Err(JournalError::Conflict(..))
    ));

    let changed = storage
        .save_activity(edit("Journal update"), Some(updated.updated_at))
        .unwrap();
    assert_eq!(titles(&storage, filter("journal ete")), ["Journal update"]);
    storage
        .save_history_activity(
            edit("Journal update"),
            vec![tag.clone()],
            changed.updated_at,
        )
        .unwrap();
    assert!(titles(&storage, filter("secondary")).is_empty());
    storage
        .save_tag(
            TagInput {
                id: tag.clone(),
                name: "Autumn".into(),
            },
            false,
        )
        .unwrap();
    assert!(titles(&storage, filter("ete")).is_empty());
    assert_eq!(titles(&storage, filter("autumn")), ["Journal update"]);
    assert_index_integrity(&storage);
    storage.close().unwrap();

    let mut storage = Storage::open(root.path()).unwrap();
    let page = storage.search_history(filter("autumn")).unwrap();
    assert_eq!(page.records[0].tags[0].name, "Autumn");
    assert_eq!(page.records[0].activity.id, id);
    storage.delete_tag(&tag).unwrap();
    assert!(titles(&storage, filter("autumn")).is_empty());
    let edited = &storage.search_history(filter("journal")).unwrap().records[0];
    assert!(edited.tags.is_empty());
    storage
        .save_history_activity(
            edit("Journal update"),
            vec![secondary],
            edited.activity.updated_at,
        )
        .unwrap();
    storage.delete_activity(&id).unwrap();
    assert!(titles(&storage, filter("journal")).is_empty());
    let associations: i64 = storage
        .connection
        .query_row("SELECT count(*) FROM activity_tags", [], |row| row.get(0))
        .unwrap();
    assert_eq!(associations, 0);
    assert_index_integrity(&storage);
}

#[test]
fn backs_up_schema_four_and_indexes_older_records() {
    let root = tempfile::tempdir().unwrap();
    let id = Uuid::new_v4().to_string();
    let profile = root.path().join("profiles").join(&id);
    fs::create_dir_all(&profile).unwrap();
    fs::write(root.path().join("active-profile"), &id).unwrap();
    let prior = Connection::open(profile.join("notehelena.sqlite3")).unwrap();
    for migration in [
        include_str!("../../migrations/001_settings.sql"),
        include_str!("../../migrations/002_calendar_events.sql"),
        include_str!("../../migrations/003_goals.sql"),
        include_str!("../../migrations/004_goals_habits.sql"),
    ] {
        prior.execute_batch(migration).unwrap();
    }
    prior.pragma_update(None, "user_version", 4).unwrap();
    prior.execute("INSERT INTO calendar_events
        (id,title,description,activity_date,category,completed,start_date,end_date,created_at,updated_at)
        VALUES (?1,'Legacy activity','Backfilled keyword','2010-01-01','Writing',1,'2010-01-01','2010-01-02',1,1)",
        [Uuid::new_v4().to_string()]).unwrap();
    prior.close().unwrap();

    let storage = Storage::open(root.path()).unwrap();
    assert_eq!(storage.schema_version().unwrap(), 6);
    assert_eq!(
        titles(&storage, filter("keyword legacy")),
        ["Legacy activity"]
    );
    assert_index_integrity(&storage);
    let backup_file = fs::read_dir(root.path().join("backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert!(backup_file
        .file_name()
        .to_string_lossy()
        .starts_with("pre-schema-5-"));
    let snapshot = Connection::open_with_flags(
        backup_file.path(),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let version: i64 = snapshot
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 4);
}

#[test]
fn browses_and_searches_indexed_history_with_large_data_and_stable_keysets() {
    let root = tempfile::tempdir().unwrap();
    let storage = Storage::open(root.path()).unwrap();
    storage.connection.execute_batch("
        WITH RECURSIVE fixtures(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM fixtures WHERE n<12000)
        INSERT INTO calendar_events (id, title, description, activity_date, category, completed, start_date, end_date, created_at, updated_at)
        SELECT printf('00000000-0000-4000-8000-%012d',n),
            CASE WHEN n%12=0 THEN 'Focused review' WHEN n%2=0 THEN 'Repeat' ELSE 'repeat' END,
            'Journal entry',date('2020-01-01',printf('+%d days',n%731)),'Work',n%2,
            date('2020-01-01',printf('+%d days',n%731)),date('2020-01-02',printf('+%d days',n%731)),1,1+n/20
        FROM fixtures;
    ").unwrap();
    let explain = |filter: HistoryFilter| {
        let (sql, args) = search_sql(
            &filter,
            search_expression(filter.search.as_str())
                .unwrap()
                .as_deref(),
            false,
        )
        .unwrap();
        let mut query = storage
            .connection
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        query
            .query_map(params_from_iter(args), |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
            .join("\n")
    };
    assert!(explain(HistoryFilter {
        start: Some("2020-12-31".into()),
        ..filter("")
    })
    .contains("INDEX calendar_history_order"));
    assert!(explain(filter("foc")).contains("VIRTUAL TABLE INDEX"));

    let expression = search_expression("repeat").unwrap();
    let filter_broad = filter("repeat");
    assert!(
        use_chronological_index(&storage.connection, &filter_broad, expression.as_deref()).unwrap()
    );
    assert!(
        !use_chronological_index(&storage.connection, &filter("foc"), Some("\"foc\"*")).unwrap()
    );
    let mut cursor = None;
    for _ in 0..4 {
        let request = HistoryFilter {
            cursor,
            ..filter("repeat")
        };
        let (original_sql, args) = search_sql(&request, expression.as_deref(), false).unwrap();
        let mut query = storage.connection.prepare(&original_sql).unwrap();
        let original = query
            .query_map(params_from_iter(args), |row| row.get::<_, String>(0))
            .unwrap()
            .take(PAGE_SIZE)
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        let page = storage.search_history(request).unwrap();
        assert_eq!(
            original,
            page.records
                .into_iter()
                .map(|record| record.activity.id)
                .collect::<Vec<_>>()
        );
        assert!(page.next.is_some());
        cursor = page.next;
    }

    let start = Instant::now();
    for sort in [Sort::Newest, Sort::Oldest, Sort::Title, Sort::Edited] {
        let mut seen = HashSet::new();
        let mut next = None;
        for _ in 0..30 {
            let page = storage
                .search_history(HistoryFilter {
                    sort,
                    cursor: next,
                    ..filter("foc")
                })
                .unwrap();
            for record in page.records {
                assert!(seen.insert(record.activity.id));
            }
            next = page.next;
            if next.is_none() {
                break;
            }
        }
        assert!(next.is_none());
        assert_eq!(seen.len(), 1000);
    }
    eprintln!(
        "Searched four sort orders over 12,000 persisted activities in {:?}",
        start.elapsed()
    );
}

#[test]
fn invalid_requests_and_database_errors_are_distinct_from_empty_results() {
    let root = tempfile::tempdir().unwrap();
    let storage = Storage::open(root.path()).unwrap();
    assert!(titles(&storage, filter("")).is_empty());
    for invalid in [
        HistoryFilter {
            start: Some("2023-02-29".into()),
            ..filter("")
        },
        HistoryFilter {
            start: Some("2024-01-01".into()),
            end: Some("2023-12-31".into()),
            ..filter("")
        },
        HistoryFilter {
            tag_ids: vec!["'".into()],
            ..filter("")
        },
        filter(&"a".repeat(241)),
    ] {
        assert!(matches!(
            storage.search_history(invalid),
            Err(JournalError::Invalid(_))
        ));
    }
    storage
        .connection
        .execute("DROP TABLE activity_fts", [])
        .unwrap();
    assert!(matches!(
        storage.search_history(filter("test")),
        Err(JournalError::Database(_))
    ));
}
