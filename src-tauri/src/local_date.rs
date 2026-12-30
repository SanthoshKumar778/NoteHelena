use chrono::{Datelike, NaiveDate};

pub(crate) fn parse_local_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .filter(|date| {
            value.len() == 10
                && date.format("%Y-%m-%d").to_string() == value
                && (1..=9999).contains(&date.year())
        })
}
