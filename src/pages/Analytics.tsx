import { ChartNoAxesCombined } from "lucide-react";
import { JournalPreview, CompletionLine } from "../components/journalPreview";
import { EmptyState, PageIntro, Panel } from "../components/surfaces";
import type { Activity } from "../lib/journal";
import { countCompleted, type JournalOverview } from "../lib/journalOverview";
import { formatDate, shiftDay } from "./calendar/dates";

const weekday = new Intl.DateTimeFormat(undefined, { weekday: "short", timeZone: "UTC" });

function WeeklyChart({ today, entries }: { today: string; entries: readonly Activity[] }) {
  const counts = new Map<string, number>();
  for (const entry of entries) counts.set(entry.date, (counts.get(entry.date) ?? 0) + 1);
  const days = Array.from({ length: 7 }, (_, index) => {
    const day = shiftDay(today, index - 6);
    return { day, count: counts.get(day) ?? 0 };
  });
  const max = Math.max(...days.map(({ count }) => count));
  if (max === 0) return <EmptyState icon={ChartNoAxesCombined} title="No activities to chart" description="Saved activities appear here when you log them in the calendar." />;

  return (
    <ol aria-label="Activity counts over the last seven days" className="chart-plot grid grid-cols-7 gap-1 px-1 text-center">
      {days.map(({ day, count }) => (
        <li className="spark-column gap-1 text-xs text-muted" key={day}>
          <span aria-hidden="true" className="rounded-sm bg-surface px-1 font-semibold tabular-nums text-ink">{count}</span>
          <progress aria-label={formatDate(day)} aria-valuetext={`${count} ${count === 1 ? "activity" : "activities"}`} className="progress-meter spark-meter" max={max} value={count} />
          <span aria-hidden="true" className="bg-surface px-1">{weekday.format(new Date(`${day}T00:00:00Z`))}</span>
        </li>
      ))}
    </ol>
  );
}

export function Analytics({ today, result, retry }: { today: string; result: JournalOverview; retry: () => void }) {
  const start = shiftDay(today, -29);
  const monthEntries = result.status === "ready" ? result.entries.filter((entry) => entry.date >= start) : null;
  return (
    <>
      <PageIntro>Analytics <em>&amp; reports</em></PageIntro>
      <div className="editorial-columns">
        <Panel aria-labelledby="weekly-activity" className="chart-stage p-[clamp(1rem,3vw,2.25rem)]">
          <div className="mb-5 flex flex-wrap items-baseline justify-between gap-2">
            <h2 id="weekly-activity" className="section-title">Daily activity</h2>
            <p className="text-sm text-muted">Last 7 days</p>
          </div>
          <JournalPreview result={result} retry={retry}>
            {(entries) => <WeeklyChart today={today} entries={entries} />}
          </JournalPreview>
        </Panel>

        <section aria-labelledby="completion-summary">
          <div className="section-rule">
            <h2 id="completion-summary" className="section-title">Completion</h2>
            <p className="text-sm text-muted">Last 30 days</p>
          </div>
          {monthEntries && (
              <div className="space-y-5 py-5">
                <dl className="grid grid-cols-2 gap-3 border-b border-rule pb-4">
                  <div>
                    <dt className="text-sm text-muted">Recorded</dt>
                    <dd className="font-display text-5xl tabular-nums">{monthEntries.length}</dd>
                  </div>
                  <div>
                    <dt className="text-sm text-muted">Completed</dt>
                    <dd className="font-display text-5xl tabular-nums">{countCompleted(monthEntries)}</dd>
                  </div>
                </dl>
                <CompletionLine label="Journal activities" entries={monthEntries} />
              </div>
          )}
        </section>
      </div>
    </>
  );
}
