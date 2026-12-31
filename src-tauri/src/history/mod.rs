mod tags;
#[cfg(test)]
mod tests;

use crate::{
    journal::{
        id as activity_id, read_activity, write_activity, Activity, ActivityInput, JournalError,
        FIELDS,
    },
    local_date::parse_local_date,
    storage::Storage,
};
use rusqlite::{params, params_from_iter, types::Value, Connection};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    sync::LazyLock,
};
pub use tags::{Tag, TagInput};

const PAGE_SIZE: usize = 40;
// For a broad match, scan in the requested chronological order and stop at one page.
const BROAD_MATCH_SAMPLE: u32 = 2048;
static PAGE_TAGS_SQL: LazyLock<String> = LazyLock::new(|| {
    let placeholders = vec!["?"; PAGE_SIZE].join(",");
    format!("SELECT tags.id,tags.name,activity_tags.activity_id FROM activity_tags
        JOIN tags ON tags.id=activity_tags.tag_id WHERE activity_tags.activity_id IN ({placeholders})
        ORDER BY tags.name_key,tags.id")
});
const START: &str = "coalesce(start_at, -9223372036854775808)";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    Newest,
    Oldest,
    Title,
    Edited,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cursor {
    id: String,
    title: String,
    date: String,
    start_at: Option<i64>,
    created_at: i64,
    updated_at: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFilter {
    search: String,
    start: Option<String>,
    end: Option<String>,
    category: Option<String>,
    completed: Option<bool>,
    tag_ids: Vec<String>,
    sort: Sort,
    cursor: Option<Cursor>,
}

#[derive(Serialize)]
pub struct HistoricalActivity {
    activity: Activity,
    tags: Vec<Tag>,
}

#[derive(Serialize)]
pub struct HistoryPage {
    records: Vec<HistoricalActivity>,
    next: Option<Cursor>,
}

#[derive(Serialize)]
pub struct HistoryOptions {
    categories: Vec<String>,
    tags: Vec<Tag>,
}

pub(crate) fn tag_ids(values: &[String]) -> Result<BTreeSet<String>, JournalError> {
    if values.len() > 32 {
        return Err(JournalError::Invalid("Choose at most 32 tags."));
    }
    values.iter().map(|id| tags::tag_id(id)).collect()
}

fn search_expression(term: &str) -> Result<Option<String>, JournalError> {
    if term.chars().count() > 240 {
        return Err(JournalError::Invalid(
            "Keep search text within 240 characters.",
        ));
    }
    let tokens = term
        .split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| format!("\"{token}\"*"))
        .collect::<Vec<_>>();
    Ok((!tokens.is_empty()).then(|| tokens.join(" AND ")))
}

fn order(sort: Sort) -> String {
    match sort {
        Sort::Newest => format!("activity_date DESC,{START} DESC,created_at DESC,id DESC"),
        Sort::Oldest => format!("activity_date,{START},created_at,id"),
        Sort::Title => "title COLLATE NOCASE,id".into(),
        Sort::Edited => "updated_at DESC,id DESC".into(),
    }
}

fn search_sql(
    filter: &HistoryFilter,
    expression: Option<&str>,
    ordered_scan: bool,
) -> Result<(String, Vec<Value>), JournalError> {
    for value in [&filter.start, &filter.end].into_iter().flatten() {
        if parse_local_date(value).is_none() {
            return Err(JournalError::Invalid("Enter valid history dates."));
        }
    }
    if matches!((&filter.start, &filter.end), (Some(start), Some(end)) if start > end) {
        return Err(JournalError::Invalid(
            "The through date must be on or after the from date.",
        ));
    }
    if filter
        .category
        .as_ref()
        .is_some_and(|value| value.chars().count() > 80 || value.contains('\0'))
    {
        return Err(JournalError::Invalid("Choose a valid category."));
    }

    let mut clauses = Vec::new();
    let mut args = Vec::new();
    if let Some(expression) = expression {
        // Unary + keeps SQLite from using the id lookup to drive a chronological scan.
        let id = if ordered_scan { "+id" } else { "id" };
        clauses.push(format!("{id} IN (SELECT d.activity_id FROM activity_fts JOIN activity_search_documents d ON d.id=activity_fts.rowid WHERE activity_fts MATCH ?)"));
        args.push(expression.to_owned().into());
    } else if !filter.search.trim().is_empty() {
        clauses.push("0".into());
    }
    for (clause, value) in [
        ("activity_date >= ?", &filter.start),
        ("activity_date <= ?", &filter.end),
        ("category = ?", &filter.category),
    ] {
        if let Some(value) = value {
            clauses.push(clause.into());
            args.push(value.clone().into());
        }
    }
    if let Some(completed) = filter.completed {
        clauses.push("completed = ?".into());
        args.push(i64::from(completed).into());
    }
    for tag in tag_ids(&filter.tag_ids)? {
        clauses.push("EXISTS (SELECT 1 FROM activity_tags WHERE activity_id=calendar_events.id AND tag_id=?)".into());
        args.push(tag.into());
    }
    if let Some(cursor) = &filter.cursor {
        if cursor.id.len() > 64
            || cursor.title.chars().count() > 160
            || parse_local_date(&cursor.date).is_none()
        {
            return Err(JournalError::Invalid(
                "The history page is invalid. Refresh the results.",
            ));
        }
        match filter.sort {
            Sort::Newest | Sort::Oldest => {
                let operator = if matches!(filter.sort, Sort::Newest) {
                    "<"
                } else {
                    ">"
                };
                clauses.push(format!(
                    "(activity_date,{START},created_at,id) {operator} (?,?,?,?)"
                ));
                args.extend([
                    cursor.date.clone().into(),
                    cursor.start_at.unwrap_or(i64::MIN).into(),
                    cursor.created_at.into(),
                    cursor.id.clone().into(),
                ]);
            }
            Sort::Title => {
                clauses.push("(title COLLATE NOCASE,id) > (?,?)".into());
                args.extend([cursor.title.clone().into(), cursor.id.clone().into()]);
            }
            Sort::Edited => {
                clauses.push("(updated_at,id) < (?,?)".into());
                args.extend([cursor.updated_at.into(), cursor.id.clone().into()]);
            }
        }
    }
    let conditions = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };
    let index = if ordered_scan {
        "INDEXED BY calendar_history_order"
    } else {
        ""
    };
    Ok((
        format!(
            "SELECT {FIELDS} FROM calendar_events {index} {conditions} ORDER BY {} LIMIT {}",
            order(filter.sort),
            PAGE_SIZE + 1
        ),
        args,
    ))
}

fn use_chronological_index(
    connection: &Connection,
    filter: &HistoryFilter,
    expression: Option<&str>,
) -> rusqlite::Result<bool> {
    let Some(expression) = expression else {
        return Ok(false);
    };
    if !matches!(filter.sort, Sort::Newest | Sort::Oldest)
        || filter.start.is_some()
        || filter.end.is_some()
        || filter.category.is_some()
        || filter.completed.is_some()
        || !filter.tag_ids.is_empty()
    {
        return Ok(false);
    }
    // This probe ends early and doesn't load activity rows or order the matches.
    let count = connection.prepare_cached(
        "SELECT count(*) FROM (SELECT rowid FROM activity_fts WHERE activity_fts MATCH ?1 LIMIT ?2)",
    )?.query_row(params![expression, BROAD_MATCH_SAMPLE], |row| row.get::<_, u32>(0))?;
    Ok(count == BROAD_MATCH_SAMPLE)
}

fn activity_tags(connection: &Connection, id: &str) -> rusqlite::Result<Vec<Tag>> {
    let mut query = connection.prepare_cached("SELECT tags.id,tags.name FROM activity_tags JOIN tags ON tags.id=activity_tags.tag_id WHERE activity_id=?1 ORDER BY tags.name_key,tags.id")?;
    let rows = query.query_map([id], tags::read_tag)?;
    rows.collect()
}

impl Storage {
    pub fn history_options(&self) -> Result<HistoryOptions, JournalError> {
        let mut query = self.connection.prepare_cached("SELECT DISTINCT category FROM calendar_events ORDER BY category COLLATE NOCASE,category")?;
        let categories = query
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(HistoryOptions {
            categories,
            tags: tags::list(&self.connection)?,
        })
    }

    pub fn search_history(&self, filter: HistoryFilter) -> Result<HistoryPage, JournalError> {
        let expression = search_expression(&filter.search)?;
        let snapshot = self.connection.unchecked_transaction()?;
        let ordered_scan = use_chronological_index(&snapshot, &filter, expression.as_deref())?;
        let (sql, args) = search_sql(&filter, expression.as_deref(), ordered_scan)?;
        let (mut records, next) = {
            let mut query = snapshot.prepare_cached(&sql)?;
            let mut rows = query.query(params_from_iter(args))?;
            let mut records = Vec::with_capacity(PAGE_SIZE);
            let mut cursor = None;
            let mut has_more = false;
            while let Some(row) = rows.next()? {
                if records.len() == PAGE_SIZE {
                    has_more = true;
                    break;
                }
                cursor = Some(Cursor {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    date: row.get(3)?,
                    start_at: row.get(5)?,
                    created_at: row.get(9)?,
                    updated_at: row.get(10)?,
                });
                records.push(HistoricalActivity {
                    activity: read_activity(row)?,
                    tags: Vec::new(),
                });
            }
            (records, if has_more { cursor } else { None })
        };
        if !records.is_empty() {
            let mut query = snapshot.prepare_cached(&PAGE_TAGS_SQL)?;
            let ids = records
                .iter()
                .map(|row| Some(row.activity.id.as_str()))
                .chain(std::iter::repeat(None))
                .take(PAGE_SIZE);
            let mut by_activity = HashMap::<String, Vec<Tag>>::new();
            for association in query.query_map(params_from_iter(ids), |row| {
                Ok((row.get::<_, String>(2)?, tags::read_tag(row)?))
            })? {
                let (id, tag) = association?;
                by_activity.entry(id).or_default().push(tag);
            }
            for record in &mut records {
                if let Some(tags) = by_activity.remove(&record.activity.id) {
                    record.tags = tags;
                }
            }
        }
        snapshot.commit()?;
        Ok(HistoryPage { records, next })
    }

    pub fn save_history_activity(
        &mut self,
        input: ActivityInput,
        selected: Vec<String>,
        expected_updated_at: i64,
    ) -> Result<Activity, JournalError> {
        let activity = activity_id(&input.id)?.to_string();
        let selected = tag_ids(&selected)?;
        let transaction = self.connection.transaction()?;
        let existing: BTreeSet<_> = activity_tags(&transaction, &activity)?
            .into_iter()
            .map(|tag| tag.id)
            .collect();
        let updated = match write_activity(&transaction, input, Some(expected_updated_at)) {
            Err(JournalError::Conflict(current, _)) => {
                return Err(JournalError::Conflict(
                    current,
                    Some(existing.into_iter().collect()),
                ));
            }
            result => result?,
        };
        for tag in existing.difference(&selected) {
            transaction.execute(
                "DELETE FROM activity_tags WHERE activity_id=?1 AND tag_id=?2",
                params![activity, tag],
            )?;
        }
        for tag in selected.difference(&existing) {
            let inserted = transaction.execute(
                "INSERT INTO activity_tags (activity_id,tag_id) SELECT ?1,id FROM tags WHERE id=?2",
                params![activity, tag],
            )?;
            if inserted == 0 {
                return Err(JournalError::Invalid(
                    "A selected tag no longer exists. Refresh tags and try again.",
                ));
            }
        }
        transaction.commit()?;
        Ok(updated)
    }
}
