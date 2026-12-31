# Database design

Use a bundled SQLite build with FTS5 and the Online Backup API. Require foreign-key enforcement on every connection, WAL mode, full synchronous durability, and a bounded busy timeout. Run writes in transactions through a serialized Rust writer. Use UUID text identifiers and UTC Unix milliseconds for instants. Use validated ISO local dates for journal and habit data. Store an IANA time-zone preference for rendering instants and computing local date windows.

## Initial logical schema

| Table | Key fields and constraints |
| --- | --- |
| journal_entries | UUID primary key, unique local date, body text, created and updated instants |
| calendar_events | UUID, title, description, activity date, category, completed flag, and creation and update instants. Use start and exclusive end local dates for all-day entries, or UTC start and end instants plus the recording IANA time zone for timed entries. Require a positive range and exactly one representation. |
| goals | UUID, title, description, category, start date, optional target date, status, progress percentage, and creation and update instants. |
| goal_milestones | UUID, goal foreign key, label, position, optional completion instant. Cascade on goal deletion. |
| goal_achievements | Integer key, goal foreign key, UTC completion instant. Cascade on deletion. |
| habits | UUID, name, description, category, and local start date. |
| habit_schedule_revisions | Habit foreign key and effective local date as a composite key, frequency, Sunday-first weekday bitmask, and pause flag. |
| habit_completions | Habit foreign key and local date as a composite key. Stores completed or missed. An existing log can be corrected or cleared. |
| attachments | UUID, journal foreign key, display filename, byte size, SHA-256 digest, import instant. Cascade metadata on journal deletion. |
| activity_events | UUID, occurred instant, operation, entity type and UUID. Keep this historical reference after entity deletion. Omit journal text and attachment contents. |
| settings | Unique key and validated typed value encoded as JSON. Path-dependent backup preferences are revalidated after restore. |
| tags | UUID, display name, and unique normalized name key. |
| activity_tags | Activity and tag foreign keys as a composite key. Cascade on deletion of either parent. |
| activity_search_documents | Stable integer row ID, unique activity foreign key, title, description, category, and combined tag text. Cascade on activity deletion. |
| activity_fts | External-content FTS5 index over the text fields of activity_search_documents. |

Index calendar ranges by representation and start, completions by date, attachments by journal ID, milestones by goal and position, and activity by descending instant and ID. Maintain search documents and their FTS index in the entity transaction, including removal on delete. Treat search data as rebuildable from canonical rows. Escape user terms for FTS syntax and bind values as SQL parameters.

Calendar queries use half-open windows and convert timed range boundaries from local dates using the configured time zone. DST tests cover short and long days. Journal and habit dates retain their original meaning after a time-zone change. Habit schedule edits apply prospectively by creating a new schedule revision. Each revision has a start date, and the most recent applicable revision determines the schedule. Reports count completed scheduled days over elapsed scheduled days in the selected range. A range with zero scheduled days shows no rate. Goal progress may be set manually or recalculated from milestone completions.

## Daily activities

The daily journal lists dated `calendar_events` rows. Multiple rows may share an activity date. The date remains fixed when the device changes time zone. The calendar reads a half-open range on the indexed activity date, fetches once per displayed month, and updates the visible counts from committed writes. The unique `journal_entries` row remains reserved for day-level journal text.

Timed activities require two times in increasing order on the same local date. Rust resolves them to UTC using the recording time zone and rejects nonexistent and ambiguous wall times. Their displayed times use that recording zone. Leaving both times blank creates a one-day all-day activity. The start and end indexes preserve the chronological model for future range queries. Client-generated UUIDs identify creation retries. An identical retry returns the committed row and never bumps its revision. A conflicting payload for an existing UUID requires an explicit revision-based retry. Calendar and History updates require the committed `updated_at` and advance it monotonically. History applies content and tag changes in one transaction, and deleting an assigned tag advances affected activity revisions.

## Activity history and search

Schema 5 backfills one search document per existing journal activity. Database triggers synchronize the documents and external-content index when activities or tag assignments change, and when tags are renamed or deleted. The journal row and tag links remain authoritative. The stable integer document IDs do not depend on the journal table’s SQLite row IDs.

Tags use trimmed display names and a unique Unicode lowercase key. An activity can have up to 32 assigned tags. Assignment updates reuse the journal validation and commit activity fields and tag links together. History edits verify the activity’s last update before writing. Deleting a tag removes its links but preserves the activities.

Rust validates and binds all values for history queries. FTS5 uses Unicode tokenization with diacritic folding. Search splits text into alphanumeric terms, treats each as a prefix, and requires every term to match somewhere in the searchable fields. A blank term browses the archive. A punctuation-only term returns no matches. Date bounds are inclusive and use the stored local activity date, and a multi-tag filter requires every selected tag.

Queries return up to 40 rows and a cursor keyed by the selected sort columns plus the activity UUID. Chronological views order by local date, start time, and creation time. Indexes support chronological, category, title, and last-edited ordering, plus tag lookups. The archive includes all saved journal activities. The planned activity audit has its own scope.

## Dashboard and productivity

The dashboard reads a consistent SQLite snapshot. Group by the indexed activity date and category for the selected range, and return counts rather than exporting full activity rows for frontend aggregation. The daily journal preview and recent list are bounded. All-time completed and pending totals include records with future activity dates.

The current day, Sunday-start week and calendar month use recorded local dates. Current periods stop at today, with the previous period limited to the same elapsed days where possible. Past periods compare their full ranges. Date windows use inclusive starts and exclusive ends in SQLite.

Schema 4 preserves schema-3 goals and milestones and adds editable dates, categories, statuses, progress, and goal completion events. Marking a milestone updates progress and status in one transaction. Manual progress is independent of milestone state until the next milestone change. Active goals are overdue after the target date and upcoming from today through the next seven days.

## Analytics and CSV reports

Reports reuse the dashboard’s daily and category aggregates. Presets include day, Sunday-start week, calendar month, and calendar year. Custom ranges include both selected dates. Current periods stop at today and compare the same elapsed time in the previous preset where possible. Historical presets compare whole periods. Custom selections compare the immediately preceding range of the same length where supported.

A date with at least one recorded activity counts as active. Consistency is the number of active dates over the number of selected dates. Streaks count consecutive active dates, productive days rank by completions, and weekday activity is normalized by how often each weekday occurs in the selected range. Completion rates use completed over recorded and remain unavailable for empty ranges.

Goal achievement events survive reopening and archiving. Schema 4 seeds one event for each legacy completed goal using its last milestone completion timestamp or goal update timestamp. Reports convert the recorded instants to the report time zone before grouping by date.

CSV reports are generated in Rust from a fresh report snapshot. The app writes a UTF-8 file in its local exports folder, with inclusive date labels and summary, category, trend, weekly, monthly, and available goal achievement rows. CSV escaping preserves multiline labels and protects spreadsheet readers from formula-like labels. Each successful export publishes a distinct file after writing and syncing it.

## Habit logs and streaks

Daily habits schedule every weekday. Weekly habits schedule one weekday, and selected-day habits schedule a chosen subset. Changes, pauses, and resumes apply to today without rewriting earlier schedule revisions. An existing log remains a valid occurrence on its date after a same-day schedule change.

A streak counts consecutive scheduled completions. Unscheduled or paused days do not break it. A missed log or an unlogged past scheduled date breaks the streak, while an unlogged today can still be completed. Correcting or clearing a log recalculates both current and longest streaks from the historical schedule.

## Migrations and recovery

Track the schema version in SQLite and apply numbered migrations transactionally. Capture a verified recovery backup before upgrading an existing profile. Database-only upgrade snapshots for existing schemas 1 through 5 use the SQLite Online Backup API and verify the self-contained database before publishing the recovery file. Profiles that have attachment references will require a verified full-profile backup before an upgrade. Reject unsupported newer schema versions with a clear recovery path. On failure preserve the existing profile and report the failing version. Include each released schema as a migration test fixture. After restore, check integrity, foreign keys, and attachment references, and rebuild search if needed.

See [architecture](architecture.md) and [storage and backup](storage-and-backup-design.md).
