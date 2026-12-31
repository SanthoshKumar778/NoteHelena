use super::{completion_rate, ActivityReport, ReportRequest};
use crate::{
    dashboard::Counts,
    productivity_error::ProductivityError,
    storage::{ensure_directory, Storage},
};
use std::io::{self, Write};
use tempfile::NamedTempFile;
use uuid::Uuid;

fn write_field(writer: &mut impl Write, value: &str) -> io::Result<()> {
    // Treat user labels as text in spreadsheet readers, including leading whitespace.
    let formula = value.starts_with(['\t', '\r', '\n'])
        || value.trim_start().starts_with(['=', '+', '-', '@']);
    writer.write_all(b"\"")?;
    if formula {
        writer.write_all(b"'")?;
    }
    writer.write_all(value.replace('"', "\"\"").as_bytes())?;
    writer.write_all(b"\"")
}

fn write_row(writer: &mut impl Write, fields: &[&str]) -> io::Result<()> {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            writer.write_all(b",")?;
        }
        write_field(writer, field)?;
    }
    writer.write_all(b"\r\n")
}

fn activity_row(
    writer: &mut impl Write,
    section: &str,
    start: &str,
    end: &str,
    label: &str,
    counts: Counts,
) -> io::Result<()> {
    write_row(
        writer,
        &[
            section,
            start,
            end,
            label,
            &(counts.completed + counts.pending).to_string(),
            &counts.completed.to_string(),
            &counts.pending.to_string(),
            &completion_rate(counts)
                .map(|rate| format!("{rate:.2}"))
                .unwrap_or_default(),
        ],
    )
}

fn write_report(writer: &mut impl Write, report: &ActivityReport) -> io::Result<()> {
    writer.write_all(b"\xef\xbb\xbf")?;
    write_row(
        writer,
        &[
            "Section",
            "From",
            "Through",
            "Label",
            "Total",
            "Completed",
            "Pending",
            "Completion rate (%)",
        ],
    )?;
    for (label, period) in [
        ("Selected period", &report.current),
        ("Previous period", &report.previous),
    ] {
        activity_row(
            writer,
            "Summary",
            &period.start,
            &period.last_day,
            label,
            period.counts,
        )?;
    }
    for category in &report.categories {
        let label = if category.category.is_empty() {
            "No category"
        } else {
            &category.category
        };
        activity_row(
            writer,
            "Category",
            &report.current.start,
            &report.current.last_day,
            label,
            category.counts,
        )?;
    }
    for (name, buckets) in [
        ("Trend", &report.trend),
        ("Weekly", &report.weekly),
        ("Monthly", &report.monthly),
    ] {
        for bucket in buckets {
            activity_row(
                writer,
                name,
                &bucket.start,
                &bucket.last_day,
                "",
                bucket.counts,
            )?;
        }
    }
    for (label, count) in [
        (
            "Goal completion events",
            report.goal_completion_events.to_string(),
        ),
        (
            "Distinct goals completed",
            report.distinct_completed_goals.to_string(),
        ),
    ] {
        write_row(
            writer,
            &[
                "Goal summary",
                &report.current.start,
                &report.current.last_day,
                label,
                &count,
                "",
                "",
                "",
            ],
        )?;
    }
    for bucket in report
        .trend
        .iter()
        .filter(|bucket| bucket.goal_completion_events > 0)
    {
        write_row(
            writer,
            &[
                "Goal achievements",
                &bucket.start,
                &bucket.last_day,
                "Goal completion events",
                &bucket.goal_completion_events.to_string(),
                &bucket.goal_completion_events.to_string(),
                "",
                "",
            ],
        )?;
    }
    Ok(())
}

impl Storage {
    pub fn export_activity_report(
        &self,
        request: &ReportRequest,
    ) -> Result<String, ProductivityError> {
        let report = self.activity_report(request)?;
        self.write_activity_report(&report)
            .map_err(ProductivityError::Export)
    }

    fn write_activity_report(&self, report: &ActivityReport) -> io::Result<String> {
        ensure_directory(&self.exports)?;
        let mut file = NamedTempFile::new_in(&self.exports)?;
        {
            let mut writer = io::BufWriter::new(file.as_file_mut());
            write_report(&mut writer, report)?;
            writer.flush()?;
        }
        file.as_file().sync_all()?;
        let path = self.exports.join(format!(
            "productivity-{}-to-{}-{}.csv",
            report.current.start,
            report.current.last_day,
            Uuid::new_v4(),
        ));
        file.persist_noclobber(&path).map_err(|error| error.error)?;
        Ok(path.to_string_lossy().into_owned())
    }
}
