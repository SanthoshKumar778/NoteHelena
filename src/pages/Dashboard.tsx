import { isTauri } from "@tauri-apps/api/core";
import { ArrowRight, BookOpen, CalendarDays, History, Plus, Target } from "lucide-react";
import { useState } from "react";
import { Button, ButtonLink } from "../components/controls";
import { GoalForm } from "../components/GoalForm";
import { GoalProgress } from "../components/GoalProgress";
import { ActivityPreviewList, CompletionLine } from "../components/journalPreview";
import { ProductivityContent } from "../components/ProductivityContent";
import { EmptyState, Panel } from "../components/surfaces";
import { recorded, type DashboardOverview, type QueryResult } from "../lib/productivity";
import { TodayHabits } from "./goals/TodayHabits";
import { formatDate, shiftDay } from "./calendar/dates";
import { PeriodExplorer, type ExplorerProps } from "./productivity/PeriodExplorer";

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

type Props = ExplorerProps & { onAddActivity: () => void; onGoalSaved: () => void; habitRevision: number; onHabitChange: () => void };

export function Dashboard({ onAddActivity, onGoalSaved, habitRevision, onHabitChange, ...explorer }: Props) {
  const { today, result, latest, retry } = explorer;
  const summary: QueryResult<DashboardOverview> = result.status === "loading" && latest ?
    { status: "ready", data: latest } : result;
  const [creating, setCreating] = useState(false);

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
          <div className="mt-6 flex flex-wrap gap-2">
            <Button className="hero-cta" disabled={!isTauri()} onClick={onAddActivity}>
              <Plus aria-hidden="true" size={16} /> Add activity
            </Button>
            <ButtonLink href="#calendar" className="hero-quiet">Open calendar</ButtonLink>
            <Button className="hero-quiet" disabled={!isTauri() || creating} onClick={() => setCreating(true)}>Create goal</Button>
          </div>
        </div>
        <DateTicket today={today} />
      </section>

      {creating && (
        <GoalForm onCancel={() => setCreating(false)} onSaved={() => { setCreating(false); onGoalSaved(); }} />
      )}

      <ProductivityContent result={summary} retry={retry}>
        {(data) => (
            <div className="editorial-columns">
              <div className="min-w-0 space-y-8">
                <section aria-labelledby="today-journal">
                  <div className="section-rule">
                    <h2 id="today-journal" className="section-title">Today’s journal</h2>
                    <a href="#calendar" className="ui-text-link">Daily journal <ArrowRight aria-hidden="true" size={14} /></a>
                  </div>
                  <dl className="grid grid-cols-3 gap-2 border-b border-rule py-4">
                    <div><dt className="text-xs text-muted">Recorded today</dt><dd className="font-display text-4xl tabular-nums">{recorded(data.today)}</dd></div>
                    <div><dt className="text-xs text-muted">Completed today</dt><dd className="font-display text-4xl tabular-nums">{data.today.completed}</dd></div>
                    <div><dt className="text-xs text-muted">Pending today</dt><dd className="font-display text-4xl tabular-nums">{data.today.pending}</dd></div>
                  </dl>
                  <div className="pt-4">
                    {data.todayActivities.length > 0 ? (
                      <>
                        <ActivityPreviewList entries={data.todayActivities} />
                        {recorded(data.today) > data.todayActivities.length && (
                          <a href="#calendar" className="ui-text-link mt-3">View all of today’s activities <ArrowRight aria-hidden="true" size={14} /></a>
                        )}
                      </>
                    ) : <EmptyState icon={BookOpen} title="No activities recorded today" description="Add an activity to start today’s journal." />}
                  </div>
                </section>

                <section aria-labelledby="recent-activity">
                  <div className="section-rule">
                    <h2 id="recent-activity" className="section-title">Recent activity</h2>
                    <a href="#activity" className="ui-text-link">View history <ArrowRight aria-hidden="true" size={14} /></a>
                  </div>
                  <div className="pt-4">
                    {data.recentActivities.length === 6 && <p className="mb-2 text-xs text-muted">Latest six activities</p>}
                    {data.recentActivities.length ? <ActivityPreviewList entries={data.recentActivities} showDate /> :
                      <EmptyState icon={History} title="No recent activity" />}
                  </div>
                </section>
              </div>

              <div className="min-w-0 space-y-7">
                <Panel aria-labelledby="journal-progress" className="p-[clamp(1rem,2.5vw,1.75rem)]">
                  <div className="flex flex-wrap items-baseline justify-between gap-2">
                    <h2 id="journal-progress" className="section-title">Progress</h2>
                    <a href="#analytics" className="ui-text-link">Analytics <ArrowRight aria-hidden="true" size={14} /></a>
                  </div>
                  <div className="my-5 space-y-4">
                    <CompletionLine label="Today" counts={data.today} />
                    <CompletionLine label="This week" counts={data.thisWeek} />
                    <CompletionLine label="This month" counts={data.thisMonth} />
                  </div>
                  <div className="border-t border-rule pt-3">
                    <h3 className="text-sm font-semibold">All-time totals</h3>
                    <dl className="mt-2 grid grid-cols-2 gap-2 text-sm tabular-nums">
                      <div><dt className="text-muted">Completed</dt><dd className="text-lg font-semibold">{data.allTime.completed}</dd></div>
                      <div><dt className="text-muted">Pending</dt><dd className="text-lg font-semibold">{data.allTime.pending}</dd></div>
                    </dl>
                  </div>
                </Panel>

                <TodayHabits today={today} revision={habitRevision} onChange={onHabitChange} />
                <section aria-labelledby="goal-progress">
                  <div className="section-rule">
                    <h2 id="goal-progress" className="section-title">Goal progress</h2>
                    <a href="#goals" className="ui-text-link">View goals <ArrowRight aria-hidden="true" size={14} /></a>
                  </div>
                  {data.goals.length === 5 && <p className="text-xs text-muted">Five active goals shown</p>}
                  {data.goals.length > 0 ? (
                    <ul className="divide-y divide-rule">
                      {data.goals.map((goal) => <li key={goal.id} className="py-3"><GoalProgress goal={goal} /></li>)}
                    </ul>
                  ) : <EmptyState icon={Target} title="No goals to track" />}
                </section>
              </div>
            </div>
        )}
      </ProductivityContent>
      <PeriodExplorer {...explorer} showStatus={summary.status === "ready"} />
    </div>
  );
}
