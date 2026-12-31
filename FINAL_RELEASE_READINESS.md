# NoteHelena 0.1.1 final release-readiness report

## Decision

The x64 NSIS installer is an unsigned release candidate for controlled testing. Public release remains pending a clean Windows client VM test with no WebView2 and no network, packaged WebView2 accessibility checks, signing, and release approval. The application build, schema 6, and ZIP backup format 1 are unchanged in Phase 14. The phase adds verification checks and updates the release documentation.

## Windows packaging and deployment

| Check | Result and scope |
| --- | --- |
| Release build and package | Windows Server 2025 CI built the 0.1.1 x64 MSVC executable and NSIS installer, and built Phase 8's 0.1.0 package as the upgrade fixture. |
| Install, launch, restart, and upgrade | The installer test used a disposable Windows account without existing NoteHelena data. Both versions launched the packaged dashboard through WebView2 and exited through the native close path. Upgrading kept the active legacy profile and its SQLite record. |
| Uninstall and reinstall | Silent uninstall removed the program even with the data-deletion flag supplied. The smoke test checked SQLite records and byte-identical attachment files and verified automatic ZIPs across the upgrade and uninstall/reinstall paths. A new installation used `%LOCALAPPDATA%\NoteHelena\data\` and reopened the same profile after reinstall. |
| WebView2 already installed | Setup and desktop launch passed on a runner where WebView2 was detected before installation. |
| Restricted network | The runner could not confirm process-scoped firewall isolation. Restricted-network launch remains unverified. |
| Downloadable installer | The workflow uploaded only the verified 0.1.1 `*setup.exe`, then downloaded the artifact and compared the file count, name, and SHA-256 with the installer tested on the runner. |
| Windows filesystem | The installed app opened both expected per-user data locations. The Windows Rust suite exercised an exclusive database sharing lock, verified that it blocked restore activation, and retried after releasing it. Full endpoint policy, restricted ACL, reparse-point and low-disk acceptance on a managed Windows client remain open. |

The signed-in download is named **NoteHelena-Windows-Installer**. GitHub retains artifacts from this workflow for 14 days. This artifact expires at 2027-01-14 15:34 UTC. Its archive digest is `sha256:cda5d1bf3ac5dd227d75157092ecb2abd9da4cda5d5351b794839495179cf543`. [Installer artifact](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52989201276/artifacts/18339569002) · [Windows workflow run](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52989201276)

## Application and data verification

| Area | Evidence |
| --- | --- |
| Dashboard | Native Linux tests checked the packaged dashboard against saved SQLite activities, current goals, and scheduled habits. The large-data fixture exercised summaries and scoped IPC. |
| Calendar and Daily Journal | Native Linux editing tests checked saved calendar activities, optimistic revision conflicts across Calendar and History, draft preservation, native close actions, failed saves, and quick-add retry. SQLite assertions checked the final values. |
| Analytics and CSV | Rust checked date and report boundaries and CSV output using real records. Native Linux exercised preset and custom ranges, CSV success and failure, distinct goal counts and completion-event counts, range labels and capped chart previews. |
| Goals and Habits | Native Linux checked milestone edits and order, retained achievements after goal deletion, next-day habit schedule revisions, dashboard completion, and historical log corrections. Rust covers lifecycle and persistence. |
| Activity History and Search | Native Linux exercised combined filters, tag creation and editing, pagination, the list and timeline, historical activity editing and deletion, and restart persistence. SQLite tests checked tag synchronization with FTS5. |
| Settings, Backup and Restore | Native Linux exercised Settings, cached and fresh verification, recovery after a damaged catalog, missing database and damaged pointer, failed staging, retry after restart, and preservation of original files. On Windows the Rust tests covered WAL recovery after a killed writer, SQLite and archive checks, staged restoration, and the sharing lock case. |
| Runtime boundaries | The packaged Linux renderer rejected unscoped filesystem and window IPC, invalid date and folder inputs, an unconfirmed restore, and a popup. |
| Accessibility | Native Linux WebKit checks covered keyboard focus, calendar navigation, confirmation dialog semantics, and minimum window size. Chromium covered both themes and five viewport sizes, plus 100%, 125%, 150%, and 200% scale emulation in both themes. Windows WebView2 scaling, keyboard-only acceptance and Narrator remain open. |

Dashboard and Analytics calculations read saved SQLite records through Rust IPC. The shipped journal stores activity descriptions. Standalone journal notes, activity-level attachment management, audit-event recording, and custom time-zone preferences remain outside the shipped scope. [Audit](FINAL_APPLICATION_AUDIT.md) · [Architecture](architecture.md) · [Phase history](DEVELOPMENT_PROGRESS.md)

The final review used the audit's issue IDs. H1, H2 and M4 are covered by the native editing regression. H3, H4 and M5 are covered by recovery tests that retain old profiles and archives across failures. M1 is addressed in the architecture and storage documentation. M2 and M6 are covered by the Analytics and Goals/Habits checks. The release benchmark follows up M3, and the accessibility checks cover L1 and L2 status and verification behavior. L3 remains open for native Windows assistive technology and scaling. [Audit findings](FINAL_APPLICATION_AUDIT.md#prioritized-findings) · [Test strategy](testing-strategy.md)

## Automated results

| Verification | Result |
| --- | --- |
| Production frontend build, frontend test suite | Passed on Linux and in the Windows workflow. Four frontend tests ran locally. |
| Rust format check, complete Rust suite | Formatting passed on Linux. All 58 Linux tests passed. The Windows CI Rust suite passed on its native target, including the Windows-specific exclusive-lock test. |
| Native release compilation | Linux Tauri release compilation and Windows x64 MSVC NSIS release build passed. |
| Native Linux release regression | Editing, product lifecycle, accessibility, and backup recovery passed using disposable real profiles. The accessibility test now waits for restore controls to be enabled after verification. |
| CI configuration | `actionlint`, PowerShell syntax parsing, and `git diff --check` passed. The retention helpers also accepted real profile files and detected changed attachment and archive bytes. |

[Windows test job](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52989201276/job/164067214202) · [Windows packaging job](https://github.com/SanthoshKumar778/NoteHelena/actions/runs/52989201276/job/164067214492) · [Test strategy](testing-strategy.md)

## Performance

The Phase 13 release comparison used 50,000 activities and real SQLite. The Calendar month's serialized IPC payload fell from 1,367,160 to 34,809 bytes. The Dashboard summary fell from 9,844 to 4,440 bytes and its habit preview from 7,071 to 1,983 bytes. Broad History SQL fell from 74.5 to 22.1 ms. Warm Dashboard load median was 1,355 ms before and 1,466 ms after. End-to-end IPC times varied across launches. No Windows performance baseline has been measured. [Method and full results](testing-strategy.md#large-data-performance-and-accessibility)

In a standalone Phase 14 rerun of the same 50,000-activity Linux release fixture, the first Dashboard load was 2,039 ms and the median of three warm launches was 1,349 ms. The payload reductions were reproduced. The request timings include the WebKit IPC round trip and are medians of three launch medians, each computed from seven requests after warmup.

| Request | Median (ms) | Serialized response (bytes) |
| --- | ---: | ---: |
| Dashboard summary | 141 | 4,440 |
| Calendar month | 151 | 34,809 |
| History broad, first page | 145 | 25,567 |
| History broad, second page | 141 | 27,875 |
| History selective | 134 | 25,897 |
| Analytics yearly | 130 | 11,604 |
| Analytics full fixture range | 143 | 23,680 |
| Dashboard habits | 155 | 1,983 |

## Release gates

1. Use a clean Windows x64 client VM with no WebView2 runtime and connectivity disabled. Install from the full NSIS package, launch, restart, and smoke-test the local workflows. Check any managed policies that affect runtime installation and profile writes.
2. In a Windows desktop session, verify keyboard-only usage, visible focus, dialog announcements and Windows Narrator at 100%, 125%, 150%, and 200% display scaling.
3. Verify the package and executable signatures and SmartScreen behavior for the signed distribution. Obtain approval before tagging or publishing a production release.

[Windows installation and troubleshooting](WINDOWS_INSTALLATION.md) · [Storage and recovery design](storage-and-backup-design.md)
