import { ArrowRight, History } from "lucide-react";
import { ActivityPreviewList, JournalPreview } from "../components/journalPreview";
import { EmptyState, PageIntro } from "../components/surfaces";
import type { Activity } from "../lib/journal";
import { newestFirst, type JournalOverview } from "../lib/journalOverview";
import { formatDate, shiftDay } from "./calendar/dates";

export function ActivityHistory({ today, result, retry }: { today: string; result: JournalOverview; retry: () => void }) {
  const start = shiftDay(today, -29);

  return (
    <>
      <PageIntro>Activity <em>history</em></PageIntro>
      <section className="max-w-4xl" aria-labelledby="journal-timeline">
        <div className="section-rule">
          <div>
            <h2 id="journal-timeline" className="section-title">Journal timeline</h2>
            <p className="mt-1 text-sm text-muted">Last 30 days</p>
          </div>
          <a href="#calendar" className="ui-text-link">Open calendar <ArrowRight aria-hidden="true" size={14} /></a>
        </div>
        <div className="pt-5">
          <JournalPreview result={result} retry={retry}>
            {(entries) => {
              const days = new Map<string, Activity[]>();
              for (const entry of entries.filter((record) => record.date >= start).sort(newestFirst)) {
                const existing = days.get(entry.date);
                if (existing) existing.push(entry);
                else days.set(entry.date, [entry]);
              }

              return days.size ? (
                <div className="space-y-6">
                  {Array.from(days, ([day, records]) => (
                    <section key={day} className="grid gap-3 border-b border-rule pb-5 @3xl:grid-cols-[minmax(12rem,0.8fr)_minmax(0,2fr)]">
                      <h3 className="font-display text-2xl"><time dateTime={day}>{formatDate(day)}</time></h3>
                      <ActivityPreviewList entries={records} />
                    </section>
                  ))}
                </div>
              ) : <EmptyState icon={History} title="No history to display" description="Your saved activities appear here in date order." />;
            }}
          </JournalPreview>
        </div>
      </section>
    </>
  );
}
