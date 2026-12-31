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
