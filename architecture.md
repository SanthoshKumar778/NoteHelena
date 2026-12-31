# NoteHelena architecture

NoteHelena is a single-user, local-first Windows desktop application. The installed app can run offline once WebView2 is available. It uses no account, telemetry, remote assets, or hosted API. The Windows installer must support offline installation, including provisioning WebView2 offline on supported Windows targets where needed.

## Application boundaries

| Layer | Responsibility |
| --- | --- |
| React, TypeScript, Vite | Bundled desktop screens, navigation, form state, and typed Tauri command clients |
| Tailwind CSS and Recharts | Shared visual tokens, responsive desktop layouts, and charts for locally computed metrics |
| Tauri 2 | Native window, narrowly scoped IPC commands, and native file pickers |
| Rust | Validation, persistence, migrations, reports, profile file accounting, backup and restore |
| SQLite and local files | Authoritative structured data and attachment bytes, respectively |

React invokes typed commands and renders returned data. Rust validates requests, binds SQL parameters, and owns filesystem access. The main local webview has a single explicit Tauri capability, a production content security policy for bundled resources and IPC, exact-origin navigation, and blocked popups. Journal text and filenames render as text. File pickers provide paths directly to Rust. Native close requests use a scoped acknowledgement so the active Calendar or History editor can resolve unsaved changes. Save waits for SQLite, Discard abandons remaining unsaved edits, and Cancel keeps the editor open. The same choices guard navigation away from a dirty activity editor. Logs record bounded diagnostics and omit local paths, input values, and database error details.

Use a single app instance and serialize ordinary database writes. The active SQLite connection enables foreign keys, WAL, full synchronous durability, and defensive mode. Backup work uses a separate Rust operation gate and a read connection that captures a committed SQLite WAL snapshot. The gate serializes backup, verification, cleanup, and restore staging independently of ordinary journal operations. Restore verifies and stages a new profile while the app runs. Ordinary startup skips restore work when no pending marker exists. With a pending restore, the window opens while verification and activation run in a background worker. Database commands wait for storage readiness. Startup requires a verified safety snapshot for a healthy active database. A missing or confirmed-corrupt database can be replaced while the earlier profile files and damaged pointer bytes are preserved. The backup service can rebuild a quarantined catalog from validated managed archives, with automatic cleanup paused until review.

## Modules

| Module | Owns |
| --- | --- |
| Dashboard | Today's journal status, calendar agenda, active goals, and habits due, derived from the other modules |
| Calendar and Daily Journal | Dated activities with a description per activity, including all-day and timed activities |
| Analytics and Reports | Date-range summaries and chart-ready aggregates over committed data |
| Goals and Habits | Goal lifecycle, milestones and recorded achievements, plus versioned habit schedules, daily logs and streaks |
| Activity History and Search | Saved journal activities, timeline and list views, combined filters, shared activity tags, and local full-text search |
| Storage and Settings | Appearance preferences, storage accounting and locations, verified backup library, automatic retention, manual backup, and staged restore |

Dashboard and reports query Rust services for projections. Calendar receives indexed month counts and full records for the selected date. Dashboard habit summaries join only the schedule effective today and today’s saved log. Broad unfiltered chronological History queries use the existing date-order index and keep the same keyset cursor. SQLite remains the source of truth. History uses cursor-based pagination, one batched tag lookup per page, and a local FTS5 index with optional date, category, completion, and tag filters. It reuses the journal’s activity validation and write path. React holds the search and view state within a session and invalidates relevant queries when a write commits. Display saved state only after Rust confirms a commit. Recoverable failures preserve the current form and tell the user how to retry. Both activity editors use the shared writer and the last saved revision. A conflict preserves the local draft and returns the latest saved activity. Reload replaces the draft. Merge and retry keeps locally edited fields, including any overlapping changes the user chooses to keep, and uses the latest saved values for other fields. Schedule fields merge together. History also rebases tag additions and removals. Calendar keeps a pending quick-add request until the draft is saved or discarded.

## Shipped data and preferences

The journal stores text in each activity description. There is no standalone day-level note or audit-event log. Activity History is a searchable view of saved activities. Settings exposes the profile attachment folder and measures its size. Backup and restore copy the UUID-named files there. Activity attachment importing, linking, browsing, and deletion would require a separate metadata schema and UI.

Timed activities retain their recording time zone. Reports use the system time zone supplied by the desktop WebView for each request. Appearance and navigation density are stored in WebView preferences outside the backup archive. No adjustable reporting time-zone preference is shipped.

## Repository layout

Keep the existing checkout and README. Put the Vite app at the repository root, with feature screens under `src/pages/`, shared UI under `src/components/`, and typed IPC clients under `src/lib/`. Put Rust application services, persistence, and Tauri commands under `src-tauri/src/`, with versioned migrations under `src-tauri/migrations/`.

The dashboard and calendar are available from the initial frontend bundle. History, Analytics, Goals, and Settings load on demand. Chart redraws are debounced during resize. Keep native installer verification separate from code and Linux runtime verification.

See [Windows installation](WINDOWS_INSTALLATION.md), [database design](database-design.md), [storage and backup](storage-and-backup-design.md), [UI guidelines](ui-design-guidelines.md), [testing strategy](testing-strategy.md), and [roadmap](development-roadmap.md).

Goals and Habits mutations go through scoped Rust commands. The dashboard reloads the relevant local view after each successful goal or habit write. Analytics consumes recorded goal achievements, including goals later reopened, archived, or deleted. Reports show repeat completion events and distinct goal identities separately. Habit schedule changes, pauses, and resumes take effect on the next local date.
