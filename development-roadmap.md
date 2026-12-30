# Development roadmap

Each phase ends with its exit check and an update to [CHECKPOINT.md](CHECKPOINT.md) and [DEVELOPMENT_PROGRESS.md](DEVELOPMENT_PROGRESS.md). Start Phase 1 after architecture approval.

| Phase | Scope | Exit check |
| --- | --- | --- |
| 0. Architecture | Align architecture, schema, storage, UI, testing, and progress documents | Documentation reviewed for internal consistency and ready for approval |
| 1. Foundation | Scaffold Tauri 2, React, TypeScript, Tailwind and Vite. Add typed IPC, offline assets, local profile, SQLite migrations, and navigation. | Production frontend builds, desktop shell starts, and a real SQLite test record survives reopen |
| 2. Journal and calendar | Journal CRUD, event editing, and attachment import and cleanup | Calendar and journal data survive restart and interrupted attachment imports recover |
| 3. Goals and habits | Milestones, schedule revisions, and habit check-ins | Real persistence and date-boundary tests pass |
| 4. Dashboard, activity and reports | Overview, activity history, FTS search, and Recharts analytics | Summaries reconcile with source rows and search follows create, update, and delete |
| 5. Storage and recovery | Settings, manual and automatic backups, and restore | Verified archive round-trip and recovery tests pass |
| 6. Windows release | Offline installer, WebView2 provisioning, upgrades, accessibility, and offline acceptance | Windows release acceptance passes with networking disabled |

Keep production data local from the first persistence work. Use disposable profiles during development until backup and restore pass their exit checks.
