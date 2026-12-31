import { ChartNoAxesCombined, PieChart as PieIcon } from "lucide-react";
import { useState } from "react";
import {
  Bar, BarChart, CartesianGrid, Legend, Pie, PieChart, ResponsiveContainer, Tooltip, XAxis, YAxis,
} from "recharts";
import { EmptyState } from "../../components/surfaces";
import { recorded, type CategoryCounts, type Period } from "../../lib/productivity";

const shortDate = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", timeZone: "UTC" });
const chartColors = [1, 2, 3, 4, 5, 6, 7].map((index) => `var(--chart-${index})`);

function formatDay(day: string) {
  return shortDate.format(new Date(`${day}T00:00:00Z`));
}

const tooltipStyle = {
  background: "var(--raised)",
  color: "var(--ink)",
  border: "1px solid var(--strong-rule)",
  borderRadius: "var(--radius-control)",
  fontSize: "0.8rem",
};

export function TrendChart({ current, previous }: { current: Period; previous: Period }) {
  const rows = Array.from({ length: Math.max(current.days.length, previous.days.length) }, (_, index) => {
    const day = current.days[index];
    const comparison = previous.days[index];
    return {
      index,
      date: day ? formatDay(day.date) : null,
      previousDate: comparison ? formatDay(comparison.date) : null,
      completed: day?.counts.completed ?? null,
      previousCompleted: comparison?.counts.completed ?? null,
      pending: day?.counts.pending ?? null,
      previousPending: comparison?.counts.pending ?? null,
    };
  });

  const maxCompleted = Math.max(1, ...rows.flatMap((row) => [row.completed ?? 0, row.previousCompleted ?? 0]));
  if (recorded(current.counts) + recorded(previous.counts) === 0) {
    return <EmptyState icon={ChartNoAxesCombined} title="No activities in these periods" description="Try an earlier period or add an activity in the calendar." />;
  }

  return (
    <>
      <div className="h-64 min-w-0">
        <ResponsiveContainer width="100%" height="100%" debounce={80}>
          <BarChart data={rows} accessibilityLayer margin={{ top: 8, right: 8, bottom: 4, left: 0 }} barGap={3}>
            <CartesianGrid vertical={false} stroke="var(--rule)" />
            <XAxis
              dataKey="index" tickFormatter={(value: number) => rows[value]?.date ?? rows[value]?.previousDate ?? ""}
              tick={{ fontSize: 11, fill: "var(--muted)" }} tickLine={false} axisLine={{ stroke: "var(--rule)" }}
              minTickGap={16} interval="preserveStartEnd"
            />
            <YAxis allowDecimals={false} domain={[0, maxCompleted]} tickCount={Math.min(maxCompleted + 1, 5)} allowDataOverflow width={32} tick={{ fontSize: 11, fill: "var(--muted)" }} tickLine={false} axisLine={false} />
            <Tooltip
              cursor={{ fill: "var(--wash)", opacity: 0.45 }}
              contentStyle={tooltipStyle}
              labelFormatter={(label) => {
                const row = rows[Number(label)];
                return [row?.date, row?.previousDate].filter(Boolean).join(" / ");
              }}
            />
            <Legend wrapperStyle={{ fontSize: "0.8rem" }} formatter={(label: string) => <span className="text-ink">{label}</span>} />
            <Bar dataKey="completed" name="Completed" fill="var(--chart-1)" radius={[3, 3, 0, 0]} maxBarSize={44} isAnimationActive={false} />
            <Bar dataKey="previousCompleted" name="Previous period" fill="var(--chart-2)" radius={[3, 3, 0, 0]} maxBarSize={44} isAnimationActive={false} />
          </BarChart>
        </ResponsiveContainer>
      </div>
      <details className="chart-details mt-3 text-sm">
        <summary className="cursor-pointer font-medium text-accent">View daily counts</summary>
        <div className="mt-2 max-h-64 overflow-auto">
          <table className="w-full text-left text-xs tabular-nums">
            <caption className="sr-only">Completed and pending activity by date for both periods</caption>
            <thead>
              <tr className="border-b border-rule">
                <th scope="col" className="p-1.5">Date</th>
                <th scope="col" className="p-1.5">Completed</th>
                <th scope="col" className="p-1.5">Pending</th>
                <th scope="col" className="p-1.5">Prior date</th>
                <th scope="col" className="p-1.5">Prior completed</th>
                <th scope="col" className="p-1.5">Prior pending</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-rule">
              {rows.map((row) => (
                <tr key={row.index}>
                  {[row.date, row.completed, row.pending, row.previousDate, row.previousCompleted, row.previousPending].map((value, index) => (
                    <td key={index} className="p-1.5">{value ?? "—"}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </>
  );
}

export function CategoryChart({ categories }: { categories: CategoryCounts[] }) {
  const [highlight, setHighlight] = useState<number>();
  if (categories.length === 0) {
    return <EmptyState icon={PieIcon} title="No categories to chart" description="Activity categories appear for the dates you select." />;
  }

  const count = chartColors.length;
  const visible = categories.length > count ? categories.slice(0, count - 1) : categories;
  const entries = visible.map(({ category, counts }, index) => ({
    label: category || "No category", value: recorded(counts), fill: chartColors[index],
  }));
  const remaining = categories.slice(visible.length);
  if (remaining.length > 0) {
    entries.push({
      label: "Other categories",
      value: remaining.reduce((total, category) => total + recorded(category.counts), 0),
      fill: chartColors[count - 1],
    });
  }
  const total = entries.reduce((amount, entry) => amount + entry.value, 0);
  const displayed = highlight === undefined ? undefined : entries[highlight];

  return (
    <>
      <div className="relative mx-auto h-48 w-full min-w-0">
        <ResponsiveContainer width="100%" height="100%" debounce={80}>
          <PieChart accessibilityLayer>
            <Pie
              data={entries} nameKey="label" dataKey="value" stroke="var(--surface)" strokeWidth={2}
              innerRadius="67%" outerRadius="95%" isAnimationActive={false}
              onMouseEnter={(_, index) => setHighlight(index)} onMouseLeave={() => setHighlight(undefined)}
            />
            <Tooltip contentStyle={tooltipStyle} itemStyle={{ color: "var(--ink)" }} />
          </PieChart>
        </ResponsiveContainer>
        <div aria-hidden="true" className="pointer-events-none absolute inset-0 grid content-center justify-items-center px-[29%] text-center">
          <span className="font-display text-4xl tabular-nums">{displayed?.value ?? total}</span>
          <span className="max-w-full truncate text-xs text-muted">{displayed?.label ?? "Activities"}</span>
        </div>
      </div>
      <ul className="divide-y divide-rule text-sm" aria-label="Category totals">
        {entries.map((entry, index) => (
          <li key={index} className="flex items-baseline gap-2 py-1.5">
            <span aria-hidden="true" className="size-2 shrink-0 self-center rounded-full" style={{ backgroundColor: entry.fill }} />
            <span className="min-w-0 flex-1 wrap-anywhere">{entry.label}</span>
            <span className="text-muted tabular-nums">{entry.value}</span>
          </li>
        ))}
      </ul>
      {remaining.length > 0 && (
        <details className="chart-details mt-2 text-sm">
          <summary className="cursor-pointer font-medium text-accent">View other categories</summary>
          <ul className="mt-2 max-h-48 divide-y divide-rule overflow-auto">
            {remaining.map(({ category, counts }) => (
              <li key={category} className="flex items-baseline gap-2 py-1.5">
                <span className="min-w-0 flex-1 wrap-anywhere">{category || "No category"}</span>
                <span className="text-muted tabular-nums">{recorded(counts)}</span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
