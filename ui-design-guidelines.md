# NoteHelena UI design guidelines

The editorial design takes its cues from the supplied reference’s brown studio backdrop, directional lighting, serif type, and layered calendar panel. NoteHelena uses original workspace imagery and its own desktop navigation and content.

## Palette and type

| Color | Base value | Role |
| --- | --- | --- |
| Espresso | `#251710` | Deep shadows and dark surfaces |
| Mocha | `#4A3024` | Layered panels and brand mark |
| Caramel | `#B78250` | Accents, detail and ambient light |
| Latte | `#E0CBB4` | Warm secondary text on the hero and brand accents |
| Warm beige | `#EEE2D0` | Light-theme accents and preview swatches |
| Ivory | `#F9F0E3` | Light surfaces and text on espresso |

Use semantic Tailwind tokens such as `canvas`, `surface`, `ink`, `muted`, `accent` and `rule` for interactive elements. Light mode uses warm paper and dark coffee ink. Dark mode uses espresso and mocha surfaces with ivory text and caramel accents. Both themes share the coffee palette and maintain visible selection, focus and error states.

Use Instrument Serif for display headings and DM Sans for UI text. The app packages Latin font subsets and their licenses locally, with system fallbacks for other scripts. Keep dates and counts legible and use tabular figures for aligned metrics. Use Lucide icons with accessible control names.

## Composition and motion

Keep the navigation in the espresso header. Let it move below the brand on narrower windows, and offer a compact icon mode with tooltips and accessible labels. Preserve one primary vertical content scroll region. Stack the journal or analytics alongside its primary view only when the content area can accommodate both.

Lead with editorial type, breathing room and rules between sections. Use paper panels for content with a natural boundary, such as the month, the edited journal entry or the appearance controls. Use dividers, date groupings, and type hierarchy for activity lists and other continuous content.

Use a layered, local hero image with directional warm light and a floating date ticket on the dashboard. Maintain readable text over the image. Keep the lower-window fog behind content, non-interactive and low in opacity. Animate fog using transforms and keep blur static. Disable fog movement and control transitions when reduced motion is requested.

## Screen patterns

- The Dashboard combines a calendar link, today’s journal, recent saved activities, weekly and monthly completion, and the goals and habits destination.
- Calendar and Daily Journal pair the month with a dated journal pane. Keep date counts, current and selected dates, save status, retry, and deletion confirmation distinct. Wrap long descriptions and form controls at minimum window width.
- Analytics shows recent activity counts and completion derived from the existing journal. Use real values with text equivalents for progress indicators. Chart axes and bars appear only where activity data supports them.
- Goals and Habits uses separate milestone and check-in areas with explicit empty states until their workflows are implemented.
- Activity History uses a dated rail in Timeline and compact divided groups in List. Keep the search field and combined filters above the results, separate tag management from filtering, and retain the selected filters when opening or editing an activity. Stack dates above their records at narrow widths and keep activity status and tags readable in both themes.
- Settings presents theme previews alongside actual storage usage, folder locations, and a grouped backup library. Keep verification and restore progress close to the actions and use confirmations for restore and cleanup. Use native file and folder dialogs.

Keep empty, loading and error states close to their relevant action. For confirmations, retain explicit action and cancellation controls. Target WCAG 2.2 AA contrast, make keyboard focus visible on interactive elements, and use text or a distinct shape alongside color to convey state. Verify both themes and navigation modes at the supported minimum window size and on a maximized desktop.

See [architecture](architecture.md) and [testing strategy](testing-strategy.md).

## Desktop keyboard and reporting

Calendar dates have one tab stop. Arrow keys move by day or week, Home and End move within the week, Page Up and Page Down change months, and Shift with either page key changes years. Enter selects the focused date. Calendar, Dashboard, and History use Pending for unfinished activities.

Backup confirmation dialogs focus Cancel, support Escape, and restore focus to their invoking control or the recovery heading. Activity deletion focuses Cancel and returns focus to a stable heading after removal. Restore progress and verification notices use live status text. Chart colors meet the 3:1 contrast target against the supported canvas and chart surface tokens in both themes. Trend tables include goal completion events and summarize charts in text.

The native minimum window is 580×420 logical pixels. Linux viewport and keyboard evidence is recorded in the testing strategy. Windows WebView2 display scaling and Narrator require a separate native check.
