# Testing strategy

Tests are planned. This documentation phase introduces no executable test suite.

| Layer | Planned checks |
| --- | --- |
| TypeScript and UI | Vite production build and TypeScript checking. Component tests for forms, routes, save errors, focus order, empty states, and chart table equivalents. |
| Rust logic | Validate local dates, DST windows, habit schedule revisions, report denominators, and typed IPC errors. |
| Persistence | Use a real SQLite database in temporary directories. Test migrations, restart persistence, cascades, transaction rollback, committed search updates, and attachment reconciliation. |
| Backup and restore | Round-trip real SQLite rows and attachments through an archive. Test WAL snapshot consistency, tampering, malformed archives, disk exhaustion, failed writes, retention, and interruption around the profile switch. |
| Windows installer and desktop | Install on a clean supported Windows machine offline, including WebView2 provisioning where needed. Run native dialogs, keyboard navigation, scaling, upgrades, and restart persistence. |

On Windows, disconnect networking before installation and first launch. Create journal entries, attachments, an event, a goal, and habit completions. Restart and verify records, search, and reports. Run manual backup, trigger the automatic scheduler while the app is open, restore into a disposable profile, and compare database records and attachment bytes. Verify an interrupted restore keeps a usable profile. Use synthetic test data only.

After scaffolding, run frontend type and build checks and Rust formatting, lint, and tests in CI. Linux Cloud can run frontend checks and Rust checks once its toolchain and native dependencies are installed. Use a Windows runner for Windows builds and a Windows test machine for installer and native desktop acceptance. Record exact commands, platform, outcomes, and commit in [development progress](DEVELOPMENT_PROGRESS.md).

See [roadmap](development-roadmap.md).
