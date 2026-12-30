import { ArrowRight, BookOpen, CalendarDays, History, Target } from "lucide-react";
import { ButtonLink } from "../components/controls";
import { ActivityPreviewList, CompletionLine, JournalPreview } from "../components/journalPreview";
import { EmptyState, Panel } from "../components/surfaces";
import { dayOrder, newestFirst, type JournalOverview } from "../lib/journalOverview";
import { calendarMonth, formatDate, shiftDay } from "./calendar/dates";

const monthFormat = new Intl.DateTimeFormat(undefined, { month: "long", timeZone: "UTC" });
const weekdayFormat = new Intl.DateTimeFormat(undefined, { weekday: "narrow", timeZone: "UTC" });

function DateTicket({ today }: { today: string }) {
  const anchor = new Date(`${today}T00:00:00Z`);
  const week = Array.from({ length: 7 }, (_, index) => shiftDay(today, index - anchor.getUTCDay()));
  return (
    <section className="date-ticket" aria-label="This week">
      <div className="mb-3 flex items-center justify-between gap-2">
        <h2 className="font-display text-2xl leading-none">{monthFormat.format(anchor)}</h2>
        <CalendarDays aria-hidden="true" size={16} strokeWidth={1.55} />
      </div>
      <ol className="ticket-days">
        {week.map((day) => (
          <li key={day} className="min-w-0">
            <abbr title={formatDate(day)} className="block text-[0.65rem] font-medium no-underline">
              {weekdayFormat.format(new Date(`${day}T00:00:00Z`))}
            </abbr>
            <span aria-current={day === today ? "date" : undefined} className="ticket-date mx-auto w-full max-w-6 text-xs tabular-nums">
              {Number(day.slice(-2))}
            </span>
          </li>
        ))}
      </ol>
    </section>
  );
}

type Props = { today: string; result: JournalOverview; retry: () => void };

export function Dashboard({ today, result, retry }: Props) {
  const weekStart = shiftDay(today, -new Date(`${today}T00:00:00Z`).getUTCDay());
  const monthStart = calendarMonth(today).start;

  return (
    <div className="space-y-[clamp(1.75rem,3.6vw,3.6rem)]">
      <section className="hero-stage" aria-labelledby="workspace-heading">
        <div className="min-w-0">
          <p className="mb-4 flex items-center gap-2 text-sm font-medium text-latte">
            <CalendarDays aria-hidden="true" size={16} strokeWidth={1.6} />
            <time dateTime={today}>{formatDate(today)}</time>
          </p>
          <h1 id="workspace-heading" data-page-heading tabIndex={-1} className="page-title hero-title">
            <span className="sr-only">Dashboard: </span>Today’s <em className="block font-normal text-[#ecd0ae]">workspace.</em>
          </h1>
          <ButtonLink href="#calendar" className="hero-cta mt-6">
            Open calendar <ArrowRight aria-hidden="true" size={16} />
          </ButtonLink>
        </div>
        <DateTicket today={today} />
      </section>

      <div className="editorial-columns">
        <div className="min-w-0 space-y-8">
          <section aria-labelledby="today-journal">
            <div className="section-rule">
              <h2 id="today-journal" className="section-title">Today’s journal</h2>
              <a href="#calendar" className="ui-text-link">Daily journal <ArrowRight aria-hidden="true" size={14} /></a>
            </div>
            <div className="pt-4">
              <JournalPreview result={result} retry={retry}>
                {(entries) => {
                  const day = entries.filter((entry) => entry.date === today).sort(dayOrder);
                  return day.length ? <ActivityPreviewList entries={day} /> : (
                    <EmptyState icon={BookOpen} title="No activities recorded today" description="Use the calendar to add an activity to your journal." />
                  );
                }}
              </JournalPreview>
            </div>
          </section>

          <section aria-labelledby="recent-activity">
            <div className="section-rule">
              <h2 id="recent-activity" className="section-title">Recent activity</h2>
              <a href="#activity" className="ui-text-link">View history <ArrowRight aria-hidden="true" size={14} /></a>
            </div>
            <div className="pt-4">
              {result.status === "ready" ? (
                result.entries.length ? <ActivityPreviewList entries={[...result.entries].sort(newestFirst).slice(0, 4)} showDate /> :
                  <EmptyState icon={History} title="No recent activity" />
              ) : <p className="text-sm text-muted">Your saved journal activities appear here.</p>}
            </div>
          </section>
        </div>

        <div className="min-w-0 space-y-7">
          <Panel aria-labelledby="journal-progress" className="p-[clamp(1rem,2.5vw,1.75rem)]">
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <h2 id="journal-progress" className="section-title">Progress</h2>
              <a href="#analytics" className="ui-text-link">Analytics <ArrowRight aria-hidden="true" size={14} /></a>
            </div>
            {result.status === "ready" ? (
              <div className="mt-5 space-y-5">
                <CompletionLine label="This week" entries={result.entries.filter((entry) => entry.date >= weekStart)} />
                <CompletionLine label="This month" entries={result.entries.filter((entry) => entry.date >= monthStart)} />
              </div>
            ) : <p className="mt-4 text-sm leading-relaxed text-muted">Weekly and monthly completion comes from your saved journal activities.</p>}
          </Panel>

          <section aria-labelledby="goal-progress">
            <div className="section-rule">
              <h2 id="goal-progress" className="section-title">Goals & habits</h2>
              <a href="#goals" className="ui-text-link">View goals <ArrowRight aria-hidden="true" size={14} /></a>
            </div>
            <EmptyState icon={Target} title="No goals or habits to track" />
          </section>
        </div>
      </div>
    </div>
  );
}
