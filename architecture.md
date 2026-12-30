# NoteHelena architecture

NoteHelena is a single-user, local-first Windows desktop application. The installed app runs with networking disabled from first launch onward. It uses no account, telemetry, remote assets, or hosted API. The Windows installer must support offline installation, including provisioning WebView2 offline on supported Windows targets where needed.

## Application boundaries

| Layer | Responsibility |
| --- | --- |
| React, TypeScript, Vite | Bundled desktop screens, navigation, form state, and typed Tauri command clients |
| Tailwind CSS and Recharts | Shared visual tokens, responsive desktop layouts, and charts for locally computed metrics |
| Tauri 2 | Native window, narrowly scoped IPC commands, and native file pickers |
| Rust | Validation, persistence, migrations, reports, attachment lifecycle, backup and restore |
| SQLite and local files | Authoritative structured data and attachment bytes, respectively |

React invokes typed commands and renders returned data. Rust validates each request, enforces invariants, and returns structured errors with stable codes. Keep SQLite and filesystem operations behind Rust services. Use parameterized queries, narrowly scoped Tauri capabilities, and a content security policy restricted to bundled resources and required Tauri IPC. Render journal text and filenames as untrusted text. Do not allow embedded content to invoke native commands. Long-running I/O runs off the UI thread and returns progress and actionable errors.

Use a single app instance and serialize ordinary database writes. Backup work uses a separate Rust operation gate and a read connection that captures a committed SQLite WAL snapshot. The gate serializes backup, verification, cleanup, and restore staging independently of ordinary journal operations. Restore verifies and stages a new profile while the app runs. Startup creates the safety snapshot and switches profiles before opening the working database connection.

## Modules

| Module | Owns |
| --- | --- |
| Dashboard | Today's journal status, calendar agenda, active goals, and habits due, derived from the other modules |
| Calendar and Daily Journal | Local-date journal entries, all-day and timed events, and journal attachments |
| Analytics and Reports | Date-range summaries and chart-ready aggregates over committed data |
| Goals and Habits | Goal lifecycle, milestones and recorded achievements, plus versioned habit schedules, daily logs and streaks |
| Activity History and Search | Saved journal activities, timeline and list views, combined filters, shared activity tags, and local full-text search |
| Storage and Settings | User preferences, storage accounting and locations, verified backup library, automatic retention, manual backup, and staged restore |

Dashboard and reports query Rust services for projections. SQLite remains the source of truth. History uses cursor-based pagination and queries a local FTS5 index with optional date, category, completion, and tag filters. It reuses the journal’s activity validation and write path. React holds the search and view state within a session and invalidates relevant queries when a write commits. Display saved state only after Rust confirms a commit. Recoverable failures preserve the current form and tell the user how to retry.

## Planned repository layout

Keep the existing checkout and README. Put the Vite app at the repository root, with feature screens under `src/pages/`, shared UI under `src/components/`, and typed IPC clients under `src/lib/`. Put Rust application services, persistence, and Tauri commands under `src-tauri/src/`, with versioned migrations under `src-tauri/migrations/`.

See [database design](database-design.md), [storage and backup](storage-and-backup-design.md), [UI guidelines](ui-design-guidelines.md), [testing strategy](testing-strategy.md), and [roadmap](development-roadmap.md).

Goals and Habits mutations go through scoped Rust commands. The dashboard reloads the relevant local view after each successful goal or habit write. Analytics consumes recorded goal achievements, including goals later reopened or archived.
