# Development roadmap

Each phase ends with its exit check and an update to [CHECKPOINT.md](CHECKPOINT.md) and [DEVELOPMENT_PROGRESS.md](DEVELOPMENT_PROGRESS.md). Start Phase 1 after architecture approval.

| Phase | Scope | Exit check |
| --- | --- | --- |
| 0. Architecture | Align architecture, schema, storage, UI, testing, and progress documents | Documentation reviewed for internal consistency and ready for approval |
| 1. Foundation | Scaffold Tauri 2, React, TypeScript, Tailwind and Vite. Add typed IPC, offline assets, local profile, SQLite migrations, and the initial desktop window. | Production frontend builds, desktop shell starts, and a real SQLite test record survives reopen |
| 2. UI design system and application shell | Light and dark themes, reusable controls, responsive sidebar, native window integration, and dashboard empty states | Frontend and desktop builds pass, navigation and preferences work, and the layout scrolls at supported window sizes |
| 3. Calendar and daily activities | Monthly calendar, daily journal activity CRUD, date counts, and debounced autosave | Activity edits and calendar counts survive restart and failed writes remain recoverable |
| 4. Goals and habits | Milestones, schedule revisions, and habit check-ins | Real persistence and date-boundary tests pass |
| 5. Dashboard, activity and reports | Overview, activity history, FTS search, and Recharts analytics | Summaries reconcile with source rows and search follows create, update, and delete |
| 6. Storage and recovery | Attachment import and cleanup, settings, manual and automatic backups, and restore | Interrupted attachment imports recover and verified archive round-trip and recovery tests pass |
| 7. Windows release | Offline installer, WebView2 provisioning, upgrades, accessibility, and offline acceptance | Windows release acceptance passes with networking disabled |

Keep production data local from the first persistence work. Use disposable profiles during development until backup and restore pass their exit checks.
