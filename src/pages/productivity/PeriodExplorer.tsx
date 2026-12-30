import { ChevronDown, ChevronLeft, ChevronRight } from "lucide-react";
import { lazy, Suspense } from "react";
import { Button, Tooltip } from "../../components/controls";
import { ProductivityContent } from "../../components/ProductivityContent";
import { Panel } from "../../components/surfaces";
import { recorded, type DashboardOverview, type Grain, type Period, type QueryResult } from "../../lib/productivity";
import { calendarMonth, shiftDay, shiftMonth } from "../calendar/dates";

const TrendChart = lazy(() => import("./ProductivityCharts").then((module) => ({ default: module.TrendChart })));
const CategoryChart = lazy(() => import("./ProductivityCharts").then((module) => ({ default: module.CategoryChart })));
const dateLabel = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });

export type ExplorerProps = {
  today: string;
  anchor: string;
  grain: Grain;
  setAnchor: (anchor: string | null) => void;
  setGrain: (grain: Grain) => void;
  result: QueryResult<DashboardOverview>;
  latest?: DashboardOverview;
  retry: () => void;
};

function startOf(date: string, grain: Grain) {
  if (grain === "month") return calendarMonth(date).start;
  if (grain === "week") return shiftDay(date, -new Date(`${date}T00:00:00Z`).getUTCDay());
  return date;
}

function move(date: string, grain: Grain, direction: -1 | 1) {
  const shifted = grain === "month" ? shiftMonth(date, direction) : shiftDay(date, direction * (grain === "week" ? 7 : 1));
  return shifted && shifted >= "0002-01-01" && shifted < "9999-01-01" ? shifted : null;
}

function periodLabel(period: Period) {
  const start = new Date(`${period.start}T00:00:00Z`);
  const end = new Date(`${period.lastDay}T00:00:00Z`);
  return period.start === period.lastDay ? dateLabel.format(start) : dateLabel.formatRange(start, end);
}

export function PeriodExplorer({
  today, anchor, grain, setAnchor, setGrain, result, retry, showStatus = true,
}: ExplorerProps & { showStatus?: boolean }) {
  const previous = move(anchor, grain, -1);
  const next = move(anchor, grain, 1);
  const isCurrent = startOf(anchor, grain) === startOf(today, grain);

  return (
    <section aria-labelledby="productivity-trends">
      <div className="section-rule mb-4">
        <h2 id="productivity-trends" className="section-title">Productivity trends</h2>
        <div className="flex flex-wrap items-center gap-1.5">
          <label className="sr-only" htmlFor="dashboard-grain">Comparison period</label>
          <span className="relative inline-flex">
            <select id="dashboard-grain" value={grain} onChange={(event) => setGrain(event.target.value as Grain)}
              className="min-h-9 appearance-none rounded-control border border-rule bg-raised py-1.5 pr-7 pl-2.5 text-sm text-ink">
              <option value="day">Daily</option>
              <option value="week">Weekly</option>
              <option value="month">Monthly</option>
            </select>
            <ChevronDown size={13} aria-hidden="true" className="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2 text-muted" />
          </span>
          <Tooltip label="Previous period">
            <Button iconOnly variant="secondary" aria-label="Previous period" disabled={!previous} onClick={() => { if (previous) setAnchor(previous); }}>
              <ChevronLeft size={16} aria-hidden="true" />
            </Button>
          </Tooltip>
          <Tooltip label="Next period">
            <Button iconOnly variant="secondary" aria-label="Next period" disabled={!next || isCurrent} onClick={() => { if (next) setAnchor(next > today ? today : next); }}>
              <ChevronRight size={16} aria-hidden="true" />
            </Button>
          </Tooltip>
          <Button disabled={isCurrent} onClick={() => setAnchor(null)}>Current period</Button>
        </div>
      </div>
      {(showStatus || result.status === "ready") && <ProductivityContent result={result} retry={retry}>
        {({ current, previous: comparison, categories }) => (
          <div className="editorial-columns">
            <Panel aria-labelledby="period-comparison" className="chart-stage p-[clamp(0.8rem,2.5vw,1.75rem)]">
              <h3 id="period-comparison" className="section-title">Completion comparison</h3>
              <dl className="my-4 grid gap-2 border-b border-rule pb-3 text-sm @md:grid-cols-2">
                <div>
                  <dt className="font-medium">{periodLabel(current)}</dt>
                  <dd className="mt-1 text-muted">{current.counts.completed} of {recorded(current.counts)} completed · {current.counts.pending} pending</dd>
                </div>
                <div>
                  <dt className="font-medium">{periodLabel(comparison)}</dt>
                  <dd className="mt-1 text-muted">{comparison.counts.completed} of {recorded(comparison.counts)} completed · {comparison.counts.pending} pending</dd>
                </div>
              </dl>
              <Suspense fallback={<p role="status" className="text-sm text-muted">Loading chart…</p>}>
                <TrendChart current={current} previous={comparison} />
              </Suspense>
            </Panel>
            <Panel aria-labelledby="activity-categories" className="p-[clamp(0.8rem,2.5vw,1.75rem)]">
              <h3 id="activity-categories" className="section-title">Activity by category</h3>
              <p className="mt-1 text-sm text-muted">{periodLabel(current)}</p>
              <Suspense fallback={<p role="status" className="text-sm text-muted">Loading chart…</p>}>
                <CategoryChart key={`${current.start}/${current.lastDay}`} categories={categories} />
              </Suspense>
            </Panel>
          </div>
        )}
      </ProductivityContent>}
    </section>
  );
}
