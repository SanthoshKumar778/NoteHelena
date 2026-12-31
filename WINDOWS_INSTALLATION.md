# NoteHelena on Windows

NoteHelena 0.1.1 is configured for a per-user x64 Windows installer. The Tauri NSIS bundle uses the NoteHelena name and icon and includes Microsoft Edge WebView2's offline installer. Once WebView2 is present, NoteHelena runs without a network connection or an account. The release candidate remains on `development` for approval and the remaining manual Windows checks.

## Build and install

On an x64 Windows build machine, install the stable Rust MSVC toolchain, Microsoft C++ Build Tools with the Windows SDK, and Node.js 24. From the repository root, run:

```powershell
rustup target add x86_64-pc-windows-msvc
npm ci
npm test
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml --features custom-protocol
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis
```

Tauri writes the setup executable under `src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis\`. For a clean installation, run the approved setup executable, then launch NoteHelena from Start. The package built by the verification workflow is unsigned and stays on the runner. An approved distribution should apply Authenticode signing and verify the executable and installer signatures.

## Upgrade, storage, and removal

Close NoteHelena, then run the newer setup executable under the same Windows account. Use **Settings → Backups and recovery → Back up now** to save a verified copy before an upgrade. The installer blocks downgrades. On first launch after an upgrade, NoteHelena opens the existing profile and applies any supported SQLite migrations.

| Location | Contents |
| --- | --- |
| `%LOCALAPPDATA%\NoteHelena\data\` | App data for new installations, including the active profile, SQLite, attachments, exports, and managed backups |
| `%LOCALAPPDATA%\com.notehelena.desktop\` | Existing pre-release profiles and backup libraries. NoteHelena opens this location in place when it has existing data and the new location has no active profile. |
| `%LOCALAPPDATA%\com.notehelena.desktop\logs\` | Local, rotated diagnostic logs |

Use Settings to open the actual storage and backup folders. Avoid moving a live database or its sidecar files. Automatic and pre-restore backups stay with local app data. Manual ZIPs can be kept on a separate local drive.

To remove the app, choose NoteHelena in **Settings → Apps → Installed apps**. The installer configuration preserves the profile and backup directories, including the legacy location. Reinstallation under the same account reuses the saved profile.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Setup cannot provision WebView2 | Check Windows and device policy for permission to install Microsoft Edge WebView2 Runtime. Use the full offline setup on an offline machine. |
| Windows shows an unknown publisher or SmartScreen warning | Check the origin and signature of the installer. Development builds can be unsigned. |
| NoteHelena cannot open local storage | Check free space and access to the folders above, then restart. Preserve the existing profile and verified archives while investigating. |
| Existing records do not appear after reinstalling | Verify the Windows account and the location shown in Settings. If both profile locations have an active pointer, the new location takes precedence. |
| A staged restore is waiting | Close and reopen NoteHelena. Startup verifies the staged copy and backs up the current profile before switching. |
| A backup or restore fails | Check available space on the app drive and the chosen destination. Settings reports the failed operation. Logs retain the operation and error category. |

## Production readiness checklist

| Area | Status | Evidence or release gate |
| --- | --- | --- |
| Scoped IPC, packaged navigation, privacy-safe diagnostics | Completed on Linux | Source capability check, runtime denial checks, and native journal-close test |
| Dependency check | Completed, with maintenance warnings tracked | npm and RustSec review, SQLite and ZIP upgrades |
| SQLite migrations, crash recovery, archive validation | Completed on Linux | Real-profile migration, killed-writer WAL recovery, and backup and restore tests |
| Desktop usability and performance | Completed on Linux and Chromium | Large history, keyboard focus, reduced motion, token contrast, and five viewport sizes |
| x64 NSIS package, upgrade, and data retention | Completed on Windows | Windows Server 2025 built both installers. The smoke test verified clean installation, Phase 8 upgrade, WebView launch, shutdown, restart, and SQLite record retention after uninstall and reinstall. [Installer run](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52903067681/job/163782249100) |
| Native frontend and Rust suites | Completed on Windows | The separate Windows test job ran the frontend checks and full desktop Rust suite. [Windows test job](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52904565630/job/163787157280) |
| Clean install without WebView2 and networking disabled | Unverified | Test on a disposable Windows VM without the runtime, then launch and use NoteHelena offline. |
| Windows display scaling and screen-reader behavior | Unverified | Check 100%, 125%, 150%, and 200% scaling, keyboard-only operation, and Narrator on the packaged app. |
| Signed installer and distribution | Pending | Verify the native results, obtain release approval, sign, and check Windows signature and SmartScreen behavior. |

See [testing strategy](testing-strategy.md), [storage and backup design](storage-and-backup-design.md), and [development progress](DEVELOPMENT_PROGRESS.md).
