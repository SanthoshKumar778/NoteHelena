# NoteHelena on Windows

NoteHelena 0.1.1 is configured for a per-user x64 Windows installer. The Tauri NSIS bundle includes the offline Microsoft Edge WebView2 installer. NoteHelena stores records locally and requires no account. The unsigned candidate is available for controlled testing. [Final release-readiness report](FINAL_RELEASE_READINESS.md)

## Download the verified installer

Open the successful workflow run while signed in to GitHub and select **NoteHelena-Windows-Installer** under **Artifacts**. Extract the ZIP and run the single 0.1.1 setup executable. The workflow retains the artifact for 14 days. This package is unsigned. Verify Authenticode signatures on both the setup and installed executable before approving a public distribution. [Windows verification run](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52989201276) · [Installer artifact](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52989201276/artifacts/18339569002)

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

Tauri writes the setup executable under `src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis\`. For a clean installation, run the approved setup executable, then launch NoteHelena from Start. On an offline computer, transfer the full setup executable before disconnecting. First-time offline provisioning on a machine without WebView2 remains a release acceptance check.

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
| Setup cannot provision WebView2 | Check Windows and device policy for permission to install Microsoft Edge WebView2 Runtime. If setup reports a runtime failure, use Microsoft's x64 Evergreen Standalone Installer or contact the device administrator, then rerun NoteHelena setup. |
| Windows shows an unknown publisher or SmartScreen warning | Check the origin and signature of the installer. Development builds can be unsigned. |
| NoteHelena cannot open local storage | Check free space and access to the folders above, then restart. Preserve the existing profile and verified archives while investigating. |
| Existing records do not appear after reinstalling | Verify the Windows account and the location shown in Settings. If both profile locations have an active pointer, the new location takes precedence. |
| A staged restore is waiting | Close and reopen NoteHelena. Startup verifies the staged copy before switching. It creates a safety archive when the current profile is healthy and preserves the original files when the active database is missing or confirmed corrupt. |
| The active profile or backup catalog is damaged | Open **Settings → Backups and recovery**. Select a verified backup or use **Find backup file**. Keep the old profile, quarantined catalog, and original archives until you have checked the recovered records. |
| A backup or restore fails | Check available space on the app drive and the chosen destination. Settings reports the failed operation. Logs retain the operation and error category. |

## Production readiness checklist

| Area | Status | Evidence or release gate |
| --- | --- | --- |
| Scoped IPC, packaged navigation, privacy-safe diagnostics | Completed on Linux | Source capability check, runtime denial checks, and native journal-close test |
| Dependency check | Completed, with maintenance warnings tracked | npm and RustSec review, SQLite and ZIP upgrades |
| SQLite migrations, crash recovery, archive validation | Completed on Linux | Real-profile migration, killed-writer WAL recovery, and backup and restore tests |
| Desktop usability and performance | Completed on Linux and Chromium | Large history, keyboard focus, reduced motion, token contrast, and five viewport sizes |
| x64 NSIS package, upgrade, and data retention | Completed on Windows CI | The smoke test covered clean installation, Phase 8 upgrade, WebView launch, shutdown, restart, uninstall and reinstall, plus preservation of SQLite records, attachment bytes and verified backup bytes. [Installer job](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52989201276/job/164067214492) |
| Native frontend and Rust suites | Completed on Windows CI | The Windows job ran the frontend checks and native desktop Rust suite, including the Windows restore sharing-lock regression. [Windows test job](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52989201276/job/164067214202) |
| WebView2 with restricted networking | Unverified | The runner could not confirm process-scoped firewall isolation. Restricted-network launch remains unverified. |
| Clean install without WebView2 and networking disabled | Unverified | Test on a disposable Windows VM without the runtime, then launch and use NoteHelena offline. |
| Windows display scaling and screen-reader behavior | Unverified | Check 100%, 125%, 150%, and 200% scaling, keyboard-only operation, and Narrator on the packaged app. |
| Signed installer and distribution | Pending | Verify the native results, obtain release approval, sign, and check Windows signature and SmartScreen behavior. |

See [testing strategy](testing-strategy.md), [storage and backup design](storage-and-backup-design.md), [development progress](DEVELOPMENT_PROGRESS.md), and the [final release-readiness report](FINAL_RELEASE_READINESS.md).
