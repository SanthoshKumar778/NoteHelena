# Development progress

Percentages measure completion against each phase's scope and exit check in the [roadmap](development-roadmap.md).

| Phase | Progress | Completed | Pending |
| --- | --- | --- | --- |
| 0. Architecture | 100% | Eight documentation deliverables created and cross-checked | Approved |
| 1. Foundation | 100% | Desktop shell, scoped IPC, SQLite profile, migrations, lifecycle and verification | Approved |
| 2. UI design system and application shell | 100% | Shared controls and themes, six destinations, native title updates, responsive dashboard empty states, and verification | Approval before Phase 3 |
| 3. Journal and calendar | 0% | None | Journal, calendar, and attachment lifecycle |
| 4. Goals and habits | 0% | None | Milestones, habit schedules, and completions |
| 5. Dashboard, activity and reports | 0% | None | Dashboard, activity, FTS search, and analytics |
| 6. Storage and recovery | 0% | None | Storage settings, automatic and manual backup, and restore |
| 7. Windows release | 0% | None | Offline installer, upgrade, and desktop acceptance |

## Phase 0 record

- Implementation details. Defined Rust as the owner of local persistence, a SQLite data model with FTS5, a staged profile restore, and an original desktop UI.
- Testing results. Documentation checked for local link resolution and repository scope. Runtime and installer checks remain pending.
- Bugs and fixes. No application bugs or fixes recorded. Prior Cloud inspection found the Rust and Linux native dependencies missing.
- Verification baseline. `b1f02600a15ad574ff33a36b3aa9cb559f16f68f` is the verified checkout commit. The architecture documents were later included in the Phase 1 commit.

## Phase 1 record

- The desktop shell uses React, TypeScript, Tailwind and Vite with bundled assets. A single-instance Tauri process owns the Rust storage connection and returns a typed storage status to the main window. Startup errors appear in the desktop UI and diagnostic details stay in local logs.
- Tauri resolves `%LOCALAPPDATA%\com.notehelena.desktop` on Windows. Rust creates `backups/`, `exports/` and an active UUID profile containing the SQLite database, `attachments/` and `staging/`. The schema begins with a JSON-valued settings table. Feature tables will arrive with their modules.
- SQLite uses bundled FTS5 support, WAL, full synchronous mode, foreign keys and a five-second busy timeout. Migration version changes are transactional. Future upgrades of an existing profile require the verified recovery-backup workflow.
- `npm run build` passed TypeScript and the Vite production build. `cargo fmt --check` passed. `cargo test --locked --no-default-features` passed four real SQLite tests covering initialization, a committed value after reopen, refusal of newer schemas, and refusal to recreate a missing active database.
- The Linux desktop binary compiled and linked with `cargo rustc --locked --features custom-protocol --bin notehelena` using an extra native search path for user-local packages. A headless X11 smoke test verified that the bundled UI showed SQLite schema 1 via IPC on two launches, both exited gracefully, and a test record survived process restart with SQLite integrity intact.
- Cloud has no system WebKitGTK development install and no sudo. The build used signature-verified Debian packages extracted in the workspace. The runtime smoke used a test-only WebKitGTK copy with its helper lookup path relocated and DMA-BUF rendering disabled for Xvfb. Those adaptations are outside the repository. Windows installer and WebView2 checks remain release work.
- The Phase 1 commit records the verified tree. The starting baseline was `b1f02600a15ad574ff33a36b3aa9cb559f16f68f`.

## Phase 2 record

- Added coordinated forest, sage, warm cream and ivory tokens, shared button, radio input, card, badge and tooltip components, and Lucide icons. The sprout mark is used in the sidebar, desktop icon and bundled favicon.
- Added a resizable shell with a collapsible sidebar, browser-history-aware navigation, keyboard focus after navigation, a theme switch and a native title that tracks the active page. Theme and sidebar preferences stay in local WebView storage. Settings reads SQLite readiness through the existing Rust command.
- The dashboard shows today's date and clear empty states for the overview, weekly and monthly visualization areas, recent activity, and goal progress. Calendar, Analytics, Goals and Activity History have empty destinations. Product data and reports remain pending.
- The TypeScript and Vite production build, Linux desktop compile, and Rust formatting check passed. Four existing SQLite tests passed. Headless Chromium verified all six destinations, Back and Forward, keyboard focus, sidebar collapse and expansion, light and dark theme switching, preference persistence, and overflow and scrolling at 580×420, 820×600, 1024×768 and 1440×900.
- The Linux Tauri smoke test verified the native title, layout at 1180×800 and 580×420, real SQLite readiness in Settings, and clean shutdown. The test used the workspace-local WebKitGTK setup from Phase 1. The Cloud accessibility bus emitted a library-version warning. Native assistive technology, Windows WebView2, high-DPI scaling and installer behavior remain unverified.
- Fixed a missing favicon discovered during the first Chromium run. The final run passed without browser console errors.
- The Phase 2 commit containing this record captures the verified tree. The starting commit was `821c12c5f6a91c03f0bdadb54f105c50a944d5f4`.

At each phase close, update the table and append implementation details, commands and outcomes, bugs and fixes, remaining work, and the verified commit. Refresh [CHECKPOINT.md](CHECKPOINT.md) at the same time.
