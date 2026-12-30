# UI design guidelines

Build an original desktop experience around a compact navigation rail, a spacious daily workspace, and contextual panels for selected items. Use an understated forest-green, sage-green, and cream palette with clear typography and ample writing space.

| Token | Color | Use |
| --- | --- | --- |
| Forest | `#173D31` | Navigation and primary actions with light text |
| Sage | `#DCE8DC` | Selected surfaces and quiet accents with dark text |
| Cream | `#FAF6EA` | Main workspace |
| Ink | `#202B25` | Body text and headings |
| Muted ink | `#4C6256` | Secondary text |
| Error | `#962E2E` | Errors paired with text or an icon |

Define tokens in the Tailwind theme and reuse them in Recharts. Use Windows system typography and bundle icons locally. At narrow widths collapse rail labels behind accessible names and stack secondary panels below the main content. Support Windows display scaling and keyboard navigation with visible focus. Target WCAG 2.2 AA contrast, respect reduced motion, and convey state with labels alongside color.

- Dashboard opens on today's agenda, journal status, goals, and habits.
- Calendar provides date navigation and a daily journal pane with attachment controls and clear save status.
- Analytics offers date filters, chart labels, and equivalent accessible tables.
- Goals and Habits shows actionable milestones and scheduled check-ins.
- Activity and Search shows chronological activity and searchable results with links to existing entities.
- Storage and Settings shows disk usage, backup timestamps and destination, backup actions, and explicit restore confirmation.

Design loading, empty, and failure states for each screen. Keep errors near the relevant action. Use native Windows file dialogs for imports, backups, and restores. Validate the layout with representative long filenames, empty history, and dense calendar days.

See [architecture](architecture.md) and [testing strategy](testing-strategy.md).
