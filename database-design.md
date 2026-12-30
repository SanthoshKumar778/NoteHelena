# Database design

Use a bundled SQLite build with FTS5 and the Online Backup API. Require foreign-key enforcement on every connection, WAL mode, full synchronous durability, and a bounded busy timeout. Run writes in transactions through a serialized Rust writer. Use UUID text identifiers and UTC Unix milliseconds for instants. Use validated ISO local dates for journal and habit data. Store an IANA time-zone preference for rendering instants and computing local date windows.

## Initial logical schema

| Table | Key fields and constraints |
| --- | --- |
| journal_entries | UUID primary key, unique local date, body text, created and updated instants |
| calendar_events | UUID, title, description, either start and exclusive end local dates for all-day events, or start and end UTC instants for timed events. Require a positive range and exactly one representation. |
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

## Migrations and recovery

Track the schema version in SQLite and apply numbered migrations transactionally. Capture a verified recovery backup before upgrading an existing profile. Reject unsupported newer schema versions with a clear recovery path. On failure preserve the existing profile and report the failing version. Include each released schema as a migration test fixture. After restore, check integrity, foreign keys, and attachment references, and rebuild search if needed.

See [architecture](architecture.md) and [storage and backup](storage-and-backup-design.md).
