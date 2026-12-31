# Testing strategy

Use disposable local profiles and synthetic records. Keep application files, test data, and backups separate from an existing user profile.

| Check | Verification |
| --- | --- |
| Frontend | Run `npm test` for capability, CSP, package configuration, and semantic palette assertions. Run `npm run build` for TypeScript and the packaged assets. |
| Rust and SQLite | Run `cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features`. The suite exercises real databases, numbered migrations, foreign keys, activity and tag changes, goals and habits, aggregation, CSV, backup, restore, and a writer terminated while a transaction is open. |
| Native IPC | Exercise normal actions from the production webview. Check that generic filesystem and window-destroy commands are denied, invalid request arguments are rejected, external navigation and popups are blocked, and Save, Discard, and Cancel resolve native close requests for both activity editors. A failed save leaves the editor and draft open. |
| Production SCA | Run `npm audit` and `cargo audit` for the lockfiles. Record identified advisories, dependency updates, and unresolved maintenance warnings. |
| Performance | Check a disposable large history for bounded pages and stable keyset cursors, then check reports and UI responsiveness while the automatic backup runs. Record fixture sizes and timings separately from Windows acceptance. |
| Accessibility | Check visible keyboard focus, skip navigation, disclosure and confirmation controls, reduced motion, both themes, and resizing. Contrast assertions cover the base semantic text and focus colors. Check system accessibility and DPI on Windows. |
| Windows package | The Windows readiness workflow builds the NSIS installer without distributing it. Its disposable profile test passed install, upgrade, launch, shutdown, reinstall, and database retention. The separate native Rust and frontend test job also passed. See the [installer result](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52903067681/job/163782249100) and [native test result](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52904565630/job/163787157280). |

The Windows release acceptance test uses a clean x64 Windows VM and another profile from a previous installation. Disable networking before clean installation and first launch, verify WebView2 provisioning, then create and restart with real journal, goal, and habit fixtures. Verify search, CSV export, manual and automatic backups, and restore. Confirm preserved data after upgrading and uninstalling. Test keyboard-only flows and Narrator at multiple display scaling settings.

See [Windows installation](WINDOWS_INSTALLATION.md) for build commands and the release checklist.


## Activity editing regression

On Linux with the Tauri build prerequisites, Python 3, curl, Xvfb, xdotool, and WebKitWebDriver installed, run:

```sh
npm test
npm run build
(cd src-tauri && cargo fmt --check && cargo test --locked --features custom-protocol)
(cd src-tauri && cargo build --locked --features custom-protocol)
dbus-run-session -- bash tests/activity-editing-native.sh
```

The native test uses a temporary app profile and a packaged renderer. It submits competing edits through the real IPC commands and checks the committed SQLite values. A temporary SQLite trigger exercises failed writes. The suite covers both conflict directions, draft preservation, merge and reload, native Save/Discard/Cancel, cancellation of navigation, and replay of one queued add after a retry. The Windows WebView2 close and navigation pass remains separate.

## Backup disaster recovery regression

Run the packaged Linux Tauri build and desktop prerequisites described above, then run:

```sh
dbus-run-session -- bash tests/native-desktop.sh backup_recovery_native.py
```

The native test corrupts catalog and pointer files in a temporary application profile and exercises Settings through a failed activation and successful recovery. It compares source ZIP and original profile bytes and checks the restored SQLite values. Rust fixtures cover a missing or corrupt active database, partial or invalid archives, quarantine, retention suspension, pointer rollback and file permission failures. The Windows-only exclusive file lock regression runs in the Windows Rust suite. Native Windows ACL, restart and WebView2 recovery acceptance require a Windows environment.

## Product consistency regression

Run the production frontend tests, the Rust suite, and the packaged desktop checks with the existing Linux prerequisites.

```sh
dbus-run-session -- bash tests/native-desktop.sh product_lifecycle_native.py
dbus-run-session -- bash tests/native-desktop.sh backup_recovery_native.py
```

The frontend suite checks the documented table list against SQLite after the numbered migrations. The Rust tests cover a schema 5 upgrade, reporting presets and custom boundaries, repeated goal completions and CSV counts, milestone edits with stale revision and removal checks, and schedule changes around midnight. The desktop tests check committed milestone rows, Analytics after goal deletion, the chart-only bucket cap, dashboard habit completion, historical correction, and schema 6 archive recovery.

## Large-data performance and accessibility

Use the same Linux runtime, date, and release features for both binaries. The native fixture creates 50,000 activities across 900 days, 24 habits with 17,280 logs, 32 goals, and 7,200 achievement events in real SQLite. It runs native startup and release IPC measurements for Dashboard, Calendar, History pages, and Analytics. Each IPC median uses seven calls after one warmup in each of three launches. Logged payload sizes are reserialized JSON bytes before compression. Startup measures from WebDriver session creation through the populated Dashboard. It includes the renderer launch and test polling.

```sh
NOTEHELENA_BINARY="$PWD/src-tauri/target/release/notehelena" NOTEHELENA_BENCH_OPTIMIZED=1 \
  dbus-run-session -- bash tests/native-desktop.sh large_data_native.py
dbus-run-session -- bash tests/native-desktop.sh accessibility_native.py
dbus-run-session -- bash tests/native-desktop.sh backup_recovery_native.py
```

For the Phase 12 baseline, use build `b4aee51444463e962ac9f28c9c7d4c80e3b32055` with `NOTEHELENA_BENCH_OPTIMIZED=0`. Keep `NOTEHELENA_BENCH_DATE` fixed for the comparison.

The Phase 13 comparison ran the baseline and candidate twice. Each table latency is the median of six process medians. Timing includes the Tauri and WebKit round trip.

| Release IPC operation | Before (ms) | After (ms) | Before (bytes) | After (bytes) |
| --- | ---: | ---: | ---: | ---: |
| Dashboard summary and previews | 128.5 | 132.0 | 9,844 | 4,440 |
| Calendar month selection | 143.5 | 150.5 | 1,367,160 | 34,809 |
| Dashboard habits | 142.5 | 149.5 | 7,071 | 1,983 |
| Broad History search, first page | 149.0 | 145.0 | 25,567 | 25,567 |
| Broad History search, second page | 141.0 | 140.0 | 27,875 | 27,875 |
| Selective History search | 148.0 | 139.5 | 25,897 | 25,897 |
| Analytics, yearly preset | 141.0 | 149.5 | 11,604 | 11,604 |
| Analytics, full fixture range | 155.5 | 152.5 | 23,680 | 23,680 |

The Calendar payload fell 97.5%, the Dashboard preview payload 54.9%, and the Dashboard habit payload 72.0%. A standalone SQLite diagnostic on the same fixture measured about 4.1 ms to fetch the month’s 1,736 full rows and 0.16 ms to group the 31 date counts using a covering index. The standalone broad History query fell from 74.5 ms to 22.1 ms with the chronological scan. The ordered path was slower for selective search, so selective and filtered searches keep the original planner path. Analytics already uses bounded goal-event reads. Its query and result sizes stayed the same.

First Dashboard load on a fresh fixture measured 3,002 and 2,034 ms before, and 2,342 and 1,938 ms after. Warm launch medians were 1,355 and 1,466 ms. The measured WebKit IPC latencies overlapped across runs. Several medians increased. The results establish smaller payloads and less SQLite work, with no consistent end-to-end latency improvement.

Linux native verification exercised date keyboard navigation, focus after History deletion and backup dialogs, backup timestamps, and the 580×420 minimum window. The restore test held an exclusive SQLite lock while the application opened, checked the progress announcement and blocked close, and confirmed that recovery finished after the lock was released. Chromium checked all six routes at five viewport sizes in both themes and navigation densities. Browser emulation also passed in both themes at 125%, 150%, and 200% device scaling. Native Windows WebView2 scaling and Narrator remain unverified.
