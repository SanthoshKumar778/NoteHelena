import { ArrowRight, Download } from "lucide-react";
import { lazy, Suspense, useRef, useState } from "react";
import { Button } from "../../components/controls";
import { GoalProgress } from "../../components/GoalProgress";
import { Panel } from "../../components/surfaces";
import { recorded } from "../../lib/productivity";
import { exportActivityReport, formatRate, type ActivityReport, type ReportBucket, type ReportRequest } from "../../lib/reports";
import { formatDate } from "../calendar/dates";
import { formatPeriod } from "../productivity/ranges";

const ActivityTrend = lazy(() => import("./ReportCharts").then((module) => ({ default: module.ActivityTrend })));
const CompletionComparison = lazy(() => import("./ReportCharts").then((module) => ({ default: module.CompletionComparison })));
const GoalAchievements = lazy(() => import("./ReportCharts").then((module) => ({ default: module.GoalAchievements })));
const GoalProgressChart = lazy(() => import("./ReportCharts").then((module) => ({ default: module.GoalProgressChart })));
const CategoryChart = lazy(() => import("../productivity/ProductivityCharts").then((module) => ({ default: module.CategoryChart })));
const weekdayNames = Array.from({ length: 7 }, (_, index) =>
  new Intl.DateTimeFormat(undefined, { weekday: "long", timeZone: "UTC" }).format(new Date(Date.UTC(2024, 0, 7 + index))),
);

function ReportExport({ request }: { request: ReportRequest }) {
  const exporting = useRef(false);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState<{ path: string } | { error: string }>();

  async function save() {
    if (exporting.current) return;
    exporting.current = true;
    setBusy(true);
    setStatus(undefined);
    try {
      setStatus({ path: await exportActivityReport(request) });
    } catch (error) {
      setStatus({ error: error instanceof Error ? error.message : "Could not export the report." });
    } finally {
      exporting.current = false;
      setBusy(false);
    }
  }

  return (
    <div className="min-w-0 space-y-2">
      <Button variant="primary" disabled={busy} onClick={() => { void save(); }}>
        <Download size={16} aria-hidden="true" /> {busy ? "Exporting…" : "Export CSV"}
      </Button>
      {status && ("path" in status ?
        <div className="space-y-1 text-sm text-muted">
          <p role="status">Saved to the local exports folder.</p>
          <details className="chart-details max-w-md">
            <summary className="cursor-pointer text-accent">Show export location</summary>
            <p className="mt-1 select-text wrap-anywhere">{status.path}</p>
          </details>
        </div> :
        <p role="alert" className="inline-alert max-w-md">{status.error}</p>)}
    </div>
  );
}

function CountsTable({ title, buckets, goalEvents = false }: { title: string; buckets: ReportBucket[]; goalEvents?: boolean }) {
  return (
    <details className="chart-details border-t border-rule py-3 text-sm">
      <summary className="cursor-pointer font-medium text-accent">{title}</summary>
      {buckets.length === 0 ? <p className="mt-2 text-muted">No activities in this range.</p> : (
        <div className="mt-2 max-h-72 overflow-auto">
          <table className="w-full text-left text-xs tabular-nums">
            <caption className="sr-only">{title}</caption>
            <thead><tr className="border-b border-rule">
              <th scope="col" className="p-2">Dates</th><th scope="col" className="p-2">Total</th>
              <th scope="col" className="p-2">Completed</th><th scope="col" className="p-2">Pending</th>
              {goalEvents && <th scope="col" className="p-2">Goal completion events</th>}
            </tr></thead>
            <tbody className="divide-y divide-rule">
              {buckets.map((row) => (
                <tr key={row.start}>
                  <th scope="row" className="p-2 text-left font-medium">{formatPeriod(row)}</th>
                  <td className="p-2">{recorded(row.counts)}</td>
                  <td className="p-2">{row.counts.completed}</td>
                  <td className="p-2">{row.counts.pending}</td>
                  {goalEvents && <td className="p-2">{row.goalCompletionEvents}</td>}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </details>
  );
}

function Rhythm({ report }: { report: ActivityReport }) {
  const { current, productiveDays, weekdays } = report;
  const ranked = weekdays.filter((day) => day.occurrences > 0 && recorded(day.counts) > 0)
    .sort((a, b) => recorded(b.counts) / b.occurrences - recorded(a.counts) / a.occurrences);
  const busiest = ranked[0];
  return (
    <section aria-labelledby="activity-rhythm" className="min-w-0">
      <div className="section-rule"><h2 id="activity-rhythm" className="section-title">Activity rhythm</h2></div>
      <div className="space-y-4 py-4">
        <p className="text-sm text-muted">
          Activity on <strong className="text-ink">{current.activeDays} of {current.days} days</strong>
          {current.activeDays > 0 && <> ({formatRate(100 * current.activeDays / current.days)}). Longest streak: <strong className="text-ink">{current.longestStreak} {current.longestStreak === 1 ? "day" : "days"}</strong></>}
          .
        </p>
        {busiest && (
          <p className="text-sm text-muted">
            Most active weekday: <strong className="text-ink">{weekdayNames[busiest.weekday]}</strong>,
            at {new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(recorded(busiest.counts) / busiest.occurrences)} activities per occurrence.
          </p>
        )}
        <div>
          <h3 className="text-sm font-semibold">Most productive days by completed activity</h3>
          {productiveDays.length ? (
            <ol className="mt-1 divide-y divide-rule text-sm">
              {productiveDays.map((day) => (
                <li key={day.date} className="flex flex-wrap justify-between gap-1 py-2">
                  <time dateTime={day.date}>{formatDate(day.date)}</time>
                  <span className="text-muted">{day.counts.completed} completed</span>
                </li>
              ))}
            </ol>
          ) : <p className="mt-2 text-sm text-muted">No completed activities in this period.</p>}
        </div>
      </div>
    </section>
  );
}

export function ReportView({ report, request }: { report: ActivityReport; request: ReportRequest }) {
  const [grouping, setGrouping] = useState<"trend" | "weekly" | "monthly">("trend");
  const { current, previous } = report;
  const metrics = [
    { label: "Activities", value: recorded(current.counts) },
    { label: "Completed", value: current.counts.completed },
    { label: "Pending", value: current.counts.pending },
    { label: "Completion rate", value: formatRate(current.completionRate) },
  ];
  const bucketLimit = 18;
  const chartBuckets = grouping === "trend" ? report.trend : report[grouping].slice(-bucketLimit);
  const truncated = grouping !== "trend" && report[grouping].length > bucketLimit;
  const chartPeriod = chartBuckets.length ? formatPeriod({
    start: chartBuckets[0].start, lastDay: chartBuckets[chartBuckets.length - 1].lastDay,
  }) : null;
  return (
    <div className="space-y-7">
      <section aria-labelledby="report-heading">
        <div className="section-rule items-start">
          <div>
            <h2 id="report-heading" className="section-title">Productivity report</h2>
            <p className="mt-1 text-sm text-muted">{formatPeriod(current)}</p>
          </div>
          <ReportExport key={JSON.stringify(request)} request={request} />
        </div>
        <dl className="grid grid-cols-2 gap-4 border-b border-rule py-5 @md:grid-cols-4">
          {metrics.map(({ label, value }) => (
            <div className="min-w-0" key={label}>
              <dt className="text-sm text-muted">{label}</dt>
              <dd className="mt-1 font-display text-[clamp(2rem,5vw,3.65rem)] leading-none tabular-nums wrap-anywhere">{value}</dd>
            </div>
          ))}
        </dl>
      </section>

      <Suspense fallback={<p role="status" className="text-sm text-muted">Loading report charts…</p>}>
        <div className="editorial-columns">
          <Panel className="chart-stage space-y-4 p-[clamp(1rem,2.5vw,1.75rem)]" aria-labelledby="report-trend">
            <div className="section-rule">
              <h2 id="report-trend" className="section-title">Productivity trend</h2>
              <div role="group" aria-label="Chart grouping" className="flex flex-wrap gap-1.5">
                {([["trend", "Trend"], ["weekly", "Weekly"], ["monthly", "Monthly"]] as const).map(([value, label]) => (
                  <Button key={value} aria-pressed={grouping === value} variant={grouping === value ? "primary" : "secondary"}
                    onClick={() => setGrouping(value)}>{label}</Button>
                ))}
              </div>
            </div>
            {grouping === "trend" ? (
              <p className="text-xs text-muted">Full selected period. Longer ranges use wider time buckets.</p>
            ) : chartPeriod && (
              <p className="text-xs text-muted">
                {truncated ? `Latest ${bucketLimit}` : "All"} {grouping === "weekly" ? "weeks" : "months"} with recorded activity · {chartPeriod}
                {truncated && ". The tables and CSV cover the full selected period."}
              </p>
            )}
            <ActivityTrend buckets={chartBuckets} summarized={grouping !== "trend"} />
            <CountsTable title="Trend counts" buckets={report.trend} goalEvents />
            <CountsTable title="Weekly activity summary" buckets={report.weekly} />
            <CountsTable title="Monthly activity summary" buckets={report.monthly} />
          </Panel>
          <Panel aria-labelledby="report-categories" className="space-y-3 p-[clamp(1rem,2.5vw,1.75rem)]">
            <h2 id="report-categories" className="section-title">Activity by category</h2>
            <CategoryChart key={`${current.start}/${current.lastDay}`} categories={report.categories} />
          </Panel>
        </div>

        <div className="editorial-columns">
          <section className="min-w-0" aria-labelledby="report-comparison">
            <div className="section-rule"><h2 id="report-comparison" className="section-title">Completion comparison</h2></div>
            <dl className="grid gap-3 py-4 text-sm @md:grid-cols-2">
              {[current, previous].map((period, index) => (
                <div key={period.start} className="min-w-0">
                  <dt className="font-medium">{index === 0 ? "Selected" : "Previous"} · {formatPeriod(period)}</dt>
                  <dd className="mt-1 text-muted">{period.counts.completed} completed · {period.counts.pending} pending · {formatRate(period.completionRate)}</dd>
                </div>
              ))}
            </dl>
            <CompletionComparison current={current} previous={previous} />
          </section>
          <Rhythm report={report} />
        </div>

        <section aria-labelledby="report-goals" className="space-y-4">
          <div className="section-rule">
            <h2 id="report-goals" className="section-title">Goals and achievements</h2>
            <a href="#goals" className="ui-text-link">View goals <ArrowRight size={14} aria-hidden="true" /></a>
          </div>
          <div className="editorial-columns">
            <Panel aria-labelledby="goal-achievements" className="space-y-3 p-4">
              <h3 id="goal-achievements" className="section-title">Achievements in this period</h3>
              <GoalAchievements buckets={report.trend} />
              <dl className="grid grid-cols-2 gap-3 text-sm">
                <div><dt>Completion events</dt><dd>{report.goalCompletionEvents}</dd></div>
                <div><dt>Distinct goals completed</dt><dd>{report.distinctCompletedGoals}</dd></div>
              </dl>
              <p className="text-xs text-muted">A goal can be completed more than once. The chart counts each event.</p>
            </Panel>
            <Panel aria-labelledby="report-goal-progress" className="space-y-3 p-4">
              <h3 id="report-goal-progress" className="section-title">Current goal progress</h3>
              <p className="text-xs text-muted">Preview of up to six goals using their current status and progress.</p>
              <GoalProgressChart goals={report.goals} />
              {report.goals.length > 0 && (
                <details className="chart-details border-t border-rule pt-3 text-sm">
                  <summary className="cursor-pointer text-accent">View goal details</summary>
                  <ul className="mt-2 divide-y divide-rule">
                    {report.goals.map((goal) => <li key={goal.id} className="py-2"><GoalProgress goal={goal} /></li>)}
                  </ul>
                </details>
              )}
            </Panel>
          </div>
        </section>
      </Suspense>
    </div>
  );
}
