import { useMemo } from "react";
import { ChartNoAxesCombined, Target } from "lucide-react";
import {
  Bar, BarChart, CartesianGrid, Legend, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis,
} from "recharts";
import { EmptyState } from "../../components/surfaces";
import { recorded, type Goal } from "../../lib/productivity";
import type { ReportBucket, ReportPeriod } from "../../lib/reports";
import { formatPeriod } from "../productivity/ranges";

const tick = { fontSize: 11, fill: "var(--muted)" };
const tooltip = {
  background: "var(--raised)",
  border: "1px solid var(--strong-rule)",
  color: "var(--ink)",
  borderRadius: "var(--radius-control)",
  fontSize: "0.8rem",
  maxWidth: "15rem",
  whiteSpace: "normal" as const,
};
const cursor = { stroke: "var(--strong-rule)", fill: "var(--wash)", opacity: 0.35 };
const legend = (label: string) => <span className="text-xs text-ink">{label}</span>;

function points(buckets: ReportBucket[]) {
  const crossesYears = buckets[0]?.start.slice(0, 4) !== buckets.at(-1)?.lastDay.slice(0, 4);
  const dateFormat = new Intl.DateTimeFormat(undefined, {
    month: "short", day: "numeric", ...(crossesYears ? { year: "numeric" } : {}), timeZone: "UTC",
  });
  return buckets.map((bucket) => {
    const start = bucket.start.slice(0, 4);
    const end = bucket.lastDay.slice(0, 4);
    const long = Date.parse(bucket.lastDay) - Date.parse(bucket.start) >= 300 * 86_400_000;
    return {
      date: long ? (start === end ? start : `${start}–${end}`) : dateFormat.format(new Date(`${bucket.start}T00:00:00Z`)),
      period: formatPeriod(bucket),
      recorded: recorded(bucket.counts),
      completed: bucket.counts.completed,
      pending: bucket.counts.pending,
      achievements: bucket.goalCompletionEvents,
    };
  });
}

export function ActivityTrend({ buckets, summarized }: { buckets: ReportBucket[]; summarized: boolean }) {
  const data = useMemo(() => points(buckets), [buckets]);
  if (!data.some((point) => point.recorded > 0)) {
    return <EmptyState icon={ChartNoAxesCombined} title="No trend for this period" description="Try a different date range or record an activity in the calendar." />;
  }
  const label = (_: unknown, entries: readonly { payload?: { period?: string } }[]) => entries[0]?.payload?.period ?? "";
  return (
    <div className="h-64 min-w-0">
      <ResponsiveContainer width="100%" height="100%" debounce={80}>
        {summarized ? (
          <BarChart data={data} accessibilityLayer>
            <CartesianGrid vertical={false} stroke="var(--rule)" />
            <XAxis dataKey="date" tick={tick} tickLine={false} minTickGap={14} axisLine={false} interval="preserveStartEnd" />
            <YAxis width={33} allowDecimals={false} tick={tick} tickLine={false} axisLine={false} />
            <Tooltip labelFormatter={label} contentStyle={tooltip} cursor={cursor} itemStyle={{ color: "var(--ink)" }} />
            <Legend formatter={legend} />
            <Bar dataKey="completed" name="Completed" stackId="counts" fill="var(--chart-1)" maxBarSize={38} isAnimationActive={false} />
            <Bar dataKey="pending" name="Pending" stackId="counts" fill="var(--chart-2)" maxBarSize={38} isAnimationActive={false} />
          </BarChart>
        ) : (
          <LineChart data={data} accessibilityLayer margin={{ top: 8, right: 12, bottom: 0, left: 0 }}>
            <CartesianGrid vertical={false} stroke="var(--rule)" />
            <XAxis dataKey="date" tick={tick} tickLine={false} minTickGap={14} axisLine={false} interval="preserveStartEnd" />
            <YAxis width={33} allowDecimals={false} tick={tick} tickLine={false} axisLine={false} />
            <Tooltip labelFormatter={label} contentStyle={tooltip} cursor={cursor} itemStyle={{ color: "var(--ink)" }} />
            <Legend formatter={legend} />
            <Line dataKey="recorded" name="Recorded" stroke="var(--chart-2)" strokeWidth={2} strokeDasharray="5 3" dot={data.length === 1} isAnimationActive={false} />
            <Line dataKey="completed" name="Completed" stroke="var(--chart-1)" strokeWidth={2.5} dot={data.length === 1} isAnimationActive={false} />
          </LineChart>
        )}
      </ResponsiveContainer>
    </div>
  );
}

export function CompletionComparison({ current, previous }: { current: ReportPeriod; previous: ReportPeriod }) {
  if (!recorded(current.counts) && !recorded(previous.counts)) {
    return <EmptyState icon={ChartNoAxesCombined} title="No activities in either period" />;
  }
  const data = [
    { name: "Selected", ...current.counts },
    { name: "Previous", ...previous.counts },
  ];
  return (
    <div className="h-52 min-w-0">
      <ResponsiveContainer width="100%" height="100%" debounce={80}>
        <BarChart data={data} accessibilityLayer>
          <CartesianGrid vertical={false} stroke="var(--rule)" />
          <XAxis dataKey="name" tick={tick} axisLine={false} tickLine={false} />
          <YAxis width={33} allowDecimals={false} tick={tick} axisLine={false} tickLine={false} />
          <Tooltip contentStyle={tooltip} cursor={cursor} itemStyle={{ color: "var(--ink)" }} />
          <Legend formatter={legend} />
          <Bar dataKey="completed" name="Completed" stackId="counts" maxBarSize={54} fill="var(--chart-1)" isAnimationActive={false} />
          <Bar dataKey="pending" name="Pending" stackId="counts" maxBarSize={54} fill="var(--chart-2)" isAnimationActive={false} />
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
}

export function GoalAchievements({ buckets }: { buckets: ReportBucket[] }) {
  const data = useMemo(() => points(buckets), [buckets]);
  if (!data.some((point) => point.achievements > 0)) {
    return <EmptyState icon={Target} title="No recorded goal achievements in this period" />;
  }
  return (
    <div className="h-48 min-w-0">
      <ResponsiveContainer width="100%" height="100%" debounce={80}>
        <BarChart data={data} accessibilityLayer margin={{ right: 8 }}>
          <XAxis dataKey="date" tick={tick} axisLine={false} tickLine={false} interval="preserveStartEnd" minTickGap={14} />
          <YAxis width={32} allowDecimals={false} tick={tick} axisLine={false} tickLine={false} />
          <Tooltip labelFormatter={(_, entries) => entries[0]?.payload?.period ?? ""} contentStyle={tooltip} cursor={cursor} itemStyle={{ color: "var(--ink)" }} />
          <Bar dataKey="achievements" name="Goal completion events" fill="var(--chart-1)" maxBarSize={32} isAnimationActive={false} />
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
}

export function GoalProgressChart({ goals }: { goals: Goal[] }) {
  if (!goals.length) return <EmptyState icon={Target} title="No goals to track" />;
  const data = goals.map((goal) => {
    const completed = goal.progress;
    return {
      id: goal.id,
      label: goal.title.length > 17 ? goal.title.slice(0, 16) + "…" : goal.title,
      title: goal.title,
      completed,
      remaining: 100 - completed,
    };
  });
  return (
    <div className="min-w-0" style={{ height: 54 + data.length * 36 }}>
      <ResponsiveContainer width="100%" height="100%" debounce={80}>
        <BarChart data={data} layout="vertical" accessibilityLayer margin={{ right: 8 }}>
          <XAxis type="number" domain={[0, 100]} tick={tick} tickFormatter={(value) => `${value}%`} />
          <YAxis type="category" dataKey="id" tick={tick} width={106} axisLine={false} tickLine={false}
            tickFormatter={(id: string) => data.find((goal) => goal.id === id)?.label ?? ""} />
          <Tooltip labelFormatter={(_, entries) => entries[0]?.payload?.title ?? ""}
            formatter={(value) => typeof value === "number" ? `${Math.round(value)}%` : "—"}
            contentStyle={tooltip} cursor={cursor} itemStyle={{ color: "var(--ink)" }} />
          <Bar dataKey="completed" name="Completed" stackId="progress" fill="var(--chart-1)" maxBarSize={20} isAnimationActive={false} />
          <Bar dataKey="remaining" name="Remaining" stackId="progress" fill="var(--chart-2)" maxBarSize={20} isAnimationActive={false} />
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
}
