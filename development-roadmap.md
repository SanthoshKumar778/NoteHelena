# Development roadmap

Each phase ends with its exit check and an update to [CHECKPOINT.md](CHECKPOINT.md) and [DEVELOPMENT_PROGRESS.md](DEVELOPMENT_PROGRESS.md). Start Phase 1 after architecture approval.

| Phase | Scope | Exit check |
| --- | --- | --- |
| 0. Architecture | Align architecture, schema, storage, UI, testing, and progress documents | Documentation reviewed for internal consistency and ready for approval |
| 1. Foundation | Scaffold Tauri 2, React, TypeScript, Tailwind and Vite. Add typed IPC, offline assets, local profile, SQLite migrations, and the initial desktop window. | Production frontend builds, desktop shell starts, and a real SQLite test record survives reopen |
| 2. UI design system and application shell | Light and dark themes, reusable controls, responsive sidebar, native window integration, and dashboard empty states | Frontend and desktop builds pass, navigation and preferences work, and the layout scrolls at supported window sizes |
| 3. Calendar and daily activities | Monthly calendar, daily journal activity CRUD, date counts, and debounced autosave | Activity edits and calendar counts survive restart and failed writes remain recoverable |
| 4. Dashboard and productivity overview | SQLite aggregates, period comparisons, category charts, quick actions, and goal creation and progress | Aggregates reconcile with journal rows after CRUD, goals persist, and charts remain usable at supported window sizes |
| 5. Analytics and reports | Preset and custom dates, productivity and goal trends, category and completion analysis, and local CSV reports | Aggregates reconcile with SQLite across boundaries and export succeeds or reports a recoverable error |
| 6. Goals and habits | Goal lifecycle, manual and milestone progress, versioned habit schedules and streaks, and dashboard completion | Earlier goals migrate safely, habit corrections preserve one log per date, and dashboard updates after writes |
| 7. Activity history and advanced search | Paginated timeline and list, editable activities, FTS5, combined filters, and tags | Migration preserves existing records, CRUD and tag changes stay searchable, and large histories paginate efficiently |
| 8. Storage and recovery | Storage settings and accounting, verified manual and automatic backups, safe retention, and staged restore including attachment bytes | Verified archive round-trip, restart activation, and failed-restore recovery pass |
| 9. Windows release | Offline installer, WebView2 provisioning, upgrades, accessibility, and offline acceptance | Windows release acceptance passes with networking disabled |

Keep production data local from the first persistence work. Use disposable profiles during development until backup and restore pass their exit checks.

Standalone daily notes, activity attachment management, a separate audit log, and a reporting time-zone preference remain outside the shipped scope. Any future work on these needs explicit product and schema decisions.
