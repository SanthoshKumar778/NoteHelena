# Database design

Use a bundled SQLite build with FTS5 and the Online Backup API. Require foreign-key enforcement on every connection, WAL mode, full synchronous durability, and a bounded busy timeout. Run writes in transactions through a serialized Rust writer. Use UUID text identifiers and UTC Unix milliseconds for instants. Use validated ISO local dates for journal and habit data. Store an IANA time-zone preference for rendering instants and computing local date windows.

## Initial logical schema

| Table | Key fields and constraints |
| --- | --- |
| journal_entries | UUID primary key, unique local date, body text, created and updated instants |
| calendar_events | UUID, title, description, activity date, category, completed flag, and creation and update instants. Use start and exclusive end local dates for all-day entries, or UTC start and end instants plus the recording IANA time zone for timed entries. Require a positive range and exactly one representation. |
| goals | UUID, title, description, status, optional target date, created and updated instants |
| goal_milestones | UUID, goal foreign key, label, position, optional completion instant. Cascade on goal deletion. |
| habits | UUID, title, description, start date, optional inclusive end date, creation instant |
| habit_schedule_revisions | Habit foreign key and effective local start date as a composite key. Create the initial revision on the habit start date. |
| habit_schedule_days | Habit ID, revision start date, and ISO weekday (1–7) as a composite key. Reference the matching revision with a composite foreign key. Require at least one weekday per revision via the service. |
| habit_completions | Habit foreign key and local date as composite key, completion instant. The service only accepts scheduled dates. |
| attachments | UUID, journal foreign key, display filename, byte size, SHA-256 digest, import instant. Cascade metadata on journal deletion. |
| activity_events | UUID, occurred instant, operation, entity type and UUID. Keep this historical reference after entity deletion. Omit journal text and attachment contents. |
| settings | Unique key and validated typed value encoded as JSON. Path-dependent backup preferences are revalidated after restore. |
| search_documents | Integer row ID, entity type and UUID with a unique constraint, title and body |
| search_fts | FTS5 index over search document title and body, with row IDs matching search_documents |

Index calendar ranges by representation and start, completions by date, attachments by journal ID, milestones by goal and position, and activity by descending instant and ID. Maintain search documents and their FTS index in the entity transaction, including removal on delete. Treat search data as rebuildable from canonical rows. Escape user terms for FTS syntax and bind values as SQL parameters.

Calendar queries use half-open windows and convert timed range boundaries from local dates using the configured time zone. DST tests cover short and long days. Journal and habit dates retain their original meaning after a time-zone change. Habit schedule edits apply prospectively by creating a new schedule revision. Each revision has a start date, and the most recent applicable revision determines the schedule. Reports count completed scheduled days over elapsed scheduled days in the selected range. A range with zero scheduled days shows no rate. Goal completion derives from milestone counts where milestones exist.

## Daily activities

The daily journal lists dated `calendar_events` rows. Multiple rows may share an activity date. The date remains fixed when the device changes time zone. The calendar reads a half-open range on the indexed activity date, fetches once per displayed month, and updates the visible counts from committed writes. The unique `journal_entries` row remains reserved for day-level journal text.

Timed activities require two times in increasing order on the same local date. Rust resolves them to UTC using the recording time zone and rejects nonexistent and ambiguous wall times. Their displayed times use that recording zone. Leaving both times blank creates a one-day all-day activity. The start and end indexes preserve the chronological model for future range queries. Client-generated UUIDs identify creation retries, and a retry updates the same record. An edit requires the record to exist.

## Dashboard and productivity

The dashboard reads a consistent SQLite snapshot. Group by the indexed activity date and category for the selected range, and return counts rather than exporting full activity rows for frontend aggregation. The daily journal preview and recent list are bounded. All-time completed and pending totals include records with future activity dates.

The current day, Sunday-start week and calendar month use recorded local dates. Current periods stop at today, with the previous period limited to the same elapsed days where possible. Past periods compare their full ranges. Date windows use inclusive starts and exclusive ends in SQLite.

Schema 3 adds goals and milestones. Marking milestones complete or reopening them updates the parent goal status in the same transaction. A goal without milestones can be completed manually. Milestone progress is the completed milestone count over the total number of milestones.

## Analytics and CSV reports

Reports reuse the dashboard’s daily and category aggregates. Presets include day, Sunday-start week, calendar month, and calendar year. Custom ranges include both selected dates. Current periods stop at today and compare the same elapsed time in the previous preset where possible. Historical presets compare whole periods. Custom selections compare the immediately preceding range of the same length where supported.

A date with at least one recorded activity counts as active. Consistency is the number of active dates over the number of selected dates. Streaks count consecutive active dates, productive days rank by completions, and weekday activity is normalized by how often each weekday occurs in the selected range. Completion rates use completed over recorded and remain unavailable for empty ranges.

Goal achievements use currently completed goals. Milestone-based goals use the last completed milestone timestamp, and goals without milestones use their recorded status update timestamp. These instants are converted to the report time zone before grouping by date. Reopened goals leave the achievement series because the existing schema stores current status.

CSV reports are generated in Rust from a fresh report snapshot. The app writes a UTF-8 file in its local exports folder, with inclusive date labels and summary, category, trend, weekly, monthly, and available goal achievement rows. CSV escaping preserves multiline labels and protects spreadsheet readers from formula-like labels. Each successful export publishes a distinct file after writing and syncing it.

## Migrations and recovery

Track the schema version in SQLite and apply numbered migrations transactionally. Capture a verified recovery backup before upgrading an existing profile. Upgrades from schemas 1 and 2 use the SQLite Online Backup API and verify the self-contained database before publishing the recovery file. Profiles that have attachment references will require a verified full-profile backup before an upgrade. Reject unsupported newer schema versions with a clear recovery path. On failure preserve the existing profile and report the failing version. Include each released schema as a migration test fixture. After restore, check integrity, foreign keys, and attachment references, and rebuild search if needed.

See [architecture](architecture.md) and [storage and backup](storage-and-backup-design.md).
