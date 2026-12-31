mod csv;
#[cfg(test)]
mod tests;

use crate::{
    dashboard::{
        category_counts, comparison_ranges, daily_counts, sum, CategoryCounts, Counts, Grain, Range,
    },
    goals::{completion_events, load_goals, Goal},
    local_date::parse_local_date,
    productivity_error::ProductivityError,
    storage::Storage,
};
use chrono::{DateTime, Datelike, Days, NaiveDate};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

type DailyCounts = BTreeMap<NaiveDate, Counts>;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Selection {
    Preset { anchor: String, grain: Grain },
    Custom { start: String, end: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRequest {
    pub today: String,
    pub time_zone: String,
    pub selection: Selection,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodSummary {
    start: String,
    last_day: String,
    counts: Counts,
    completion_rate: Option<f64>,
    days: u64,
    active_days: usize,
    longest_streak: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Bucket {
    start: String,
    last_day: String,
    counts: Counts,
    goal_completion_events: u64,
}

#[derive(Debug, Serialize)]
struct ProductiveDay {
    date: String,
    counts: Counts,
}

#[derive(Debug, Default, Serialize)]
struct WeekdayPattern {
    weekday: usize,
    occurrences: u64,
    counts: Counts,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityReport {
    current: PeriodSummary,
    previous: PeriodSummary,
    trend: Vec<Bucket>,
    weekly: Vec<Bucket>,
    monthly: Vec<Bucket>,
    categories: Vec<CategoryCounts>,
    weekdays: Vec<WeekdayPattern>,
    productive_days: Vec<ProductiveDay>,
    goal_completion_events: u64,
    distinct_completed_goals: usize,
    goals: Vec<Goal>,
}

fn report_date(value: &str) -> Result<NaiveDate, ProductivityError> {
    parse_local_date(value)
        .filter(|date| (2..=9998).contains(&date.year()))
        .ok_or(ProductivityError::Invalid(
            "Enter a valid report date between years 2 and 9998.",
        ))
}

fn report_ranges(request: &ReportRequest) -> Result<(Range, Range), ProductivityError> {
    let today = report_date(&request.today)?;
    match &request.selection {
        Selection::Preset { anchor, grain } => {
            let anchor = report_date(anchor)?;
            if anchor > today {
                return Err(ProductivityError::Invalid(
                    "Choose a report date on or before today.",
                ));
            }
            Ok(comparison_ranges(today, anchor, *grain))
        }
        Selection::Custom { start, end } => {
            let start = report_date(start)?;
            let end = report_date(end)?;
            if start > end || end > today {
                return Err(ProductivityError::Invalid(
                    "Choose an end date on or after the start date and no later than today.",
                ));
            }
            let end = end.succ_opt().unwrap();
            let previous_start =
                (start - (end - start)).max(NaiveDate::from_ymd_opt(1, 1, 1).unwrap());
            Ok((
                Range { start, end },
                Range {
                    start: previous_start,
                    end: start,
                },
            ))
        }
    }
}

fn completion_rate(counts: Counts) -> Option<f64> {
    let total = counts.completed + counts.pending;
    (total > 0).then(|| 100.0 * counts.completed as f64 / total as f64)
}

fn summarize(range: Range, counts_by_day: &DailyCounts) -> PeriodSummary {
    let counts = sum(counts_by_day.values().copied());
    let (mut longest_streak, mut streak, mut previous_day) = (0, 0, None);
    for day in counts_by_day.keys().copied() {
        streak = if day.pred_opt() == previous_day {
            streak + 1
        } else {
            1
        };
        longest_streak = longest_streak.max(streak);
        previous_day = Some(day);
    }
    PeriodSummary {
        start: range.start.to_string(),
        last_day: range.end.pred_opt().unwrap().to_string(),
        counts,
        completion_rate: completion_rate(counts),
        days: (range.end - range.start).num_days() as u64,
        active_days: counts_by_day.len(),
        longest_streak,
    }
}

fn weekday_patterns(range: Range, daily: &DailyCounts) -> Vec<WeekdayPattern> {
    let days = (range.end - range.start).num_days() as u64;
    let start = range.start.weekday().num_days_from_sunday() as usize;
    let mut patterns: Vec<_> = (0..7)
        .map(|weekday| WeekdayPattern {
            weekday,
            occurrences: days / 7 + u64::from(((weekday + 7 - start) % 7) < (days % 7) as usize),
            counts: Counts::default(),
        })
        .collect();
    for (day, counts) in daily {
        let index = day.weekday().num_days_from_sunday() as usize;
        patterns[index].counts.completed += counts.completed;
        patterns[index].counts.pending += counts.pending;
    }
    patterns
}

fn sparse_summary(range: Range, daily: &DailyCounts, grain: Grain) -> Vec<Bucket> {
    let mut groups = BTreeMap::<NaiveDate, Counts>::new();
    for (date, counts) in daily {
        let start = grain.period(*date).start.max(range.start);
        let bucket = groups.entry(start).or_default();
        bucket.completed += counts.completed;
        bucket.pending += counts.pending;
    }
    groups
        .into_iter()
        .map(|(start, counts)| Bucket {
            start: start.to_string(),
            last_day: grain
                .period(start)
                .end
                .min(range.end)
                .pred_opt()
                .unwrap()
                .to_string(),
            counts,
            goal_completion_events: 0,
        })
        .collect()
}

fn trend(range: Range, daily: &DailyCounts, goals: &BTreeMap<NaiveDate, u64>) -> Vec<Bucket> {
    let days = (range.end - range.start).num_days();
    let grain = match days {
        0..=31 => Grain::Day,
        32..=120 => Grain::Week,
        121..=730 => Grain::Month,
        _ => Grain::Year,
    };
    let years_per_point = ((range.end.year() - range.start.year() + 1) + 39) / 40;
    let mut start = range.start;
    let mut points = Vec::new();
    while start < range.end {
        let boundary = if matches!(grain, Grain::Year) {
            NaiveDate::from_ymd_opt(start.year() + years_per_point, 1, 1).unwrap()
        } else {
            grain.period(start).end
        };
        let end = boundary.min(range.end);
        points.push(Bucket {
            start: start.to_string(),
            last_day: (end - Days::new(1)).to_string(),
            counts: sum(daily.range(start..end).map(|(_, counts)| *counts)),
            goal_completion_events: goals.range(start..end).map(|(_, count)| count).sum(),
        });
        start = end;
    }
    points
}

impl Storage {
    pub fn activity_report(
        &self,
        request: &ReportRequest,
    ) -> Result<ActivityReport, ProductivityError> {
        let (range, previous) = report_ranges(request)?;
        let zone = request.time_zone.parse::<Tz>().map_err(|_| {
            ProductivityError::Invalid(
                "Your time zone is unavailable. Check your system time zone.",
            )
        })?;

        let connection = self.connection.unchecked_transaction()?;
        let daily = daily_counts(&connection, range)?;
        let comparison = daily_counts(&connection, previous)?;
        let categories = category_counts(&connection, range)?;
        let goals = load_goals(&connection, 6, report_date(&request.today)?, false)?;
        let mut goal_days = BTreeMap::<NaiveDate, u64>::new();
        let utc_midnight = |day: NaiveDate| {
            day.and_hms_opt(0, 0, 0)
                .unwrap()
                .and_utc()
                .timestamp_millis()
        };
        // All IANA offsets fit within a day. Filter again using the actual local date,
        // including zones with skipped days or shifted midnight.
        let from = utc_midnight(range.start - Days::new(1));
        let until = utc_midnight(range.end + Days::new(1));
        let mut completed_ids = HashSet::new();
        for (id, timestamp) in completion_events(&connection, from, until)? {
            let Some(date) = DateTime::from_timestamp_millis(timestamp) else {
                continue;
            };
            let local = date.with_timezone(&zone).date_naive();
            if local >= range.start && local < range.end {
                *goal_days.entry(local).or_default() += 1;
                completed_ids.insert(id);
            }
        }
        connection.commit()?;

        let mut most_productive: Vec<_> = daily
            .iter()
            .filter(|(_, counts)| counts.completed > 0)
            .collect();
        most_productive.sort_by_key(|(date, counts)| (std::cmp::Reverse(counts.completed), **date));
        Ok(ActivityReport {
            current: summarize(range, &daily),
            previous: summarize(previous, &comparison),
            trend: trend(range, &daily, &goal_days),
            weekly: sparse_summary(range, &daily, Grain::Week),
            monthly: sparse_summary(range, &daily, Grain::Month),
            categories,
            weekdays: weekday_patterns(range, &daily),
            productive_days: most_productive
                .into_iter()
                .take(3)
                .map(|(date, counts)| ProductiveDay {
                    date: (*date).to_string(),
                    counts: *counts,
                })
                .collect(),
            goal_completion_events: goal_days.values().sum(),
            distinct_completed_goals: completed_ids.len(),
            goals,
        })
    }
}
