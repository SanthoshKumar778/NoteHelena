import { productivityCommand, type CategoryCounts, type Counts, type Goal, type Grain } from "./productivity";

export type ReportGrain = Grain | "year";
export type ReportSelection =
  | { kind: "preset"; grain: ReportGrain; anchor: string }
  | { kind: "custom"; start: string; end: string };

export type ReportRequest = { today: string; timeZone: string; selection: ReportSelection };
export type ReportPeriod = {
  start: string;
  lastDay: string;
  counts: Counts;
  completionRate: number | null;
  days: number;
  activeDays: number;
  longestStreak: number;
};
export type ReportBucket = {
  start: string;
  lastDay: string;
  counts: Counts;
  goalCompletionEvents: number;
};
export type ActivityReport = {
  current: ReportPeriod;
  previous: ReportPeriod;
  trend: ReportBucket[];
  weekly: ReportBucket[];
  monthly: ReportBucket[];
  categories: CategoryCounts[];
  weekdays: { weekday: number; occurrences: number; counts: Counts }[];
  productiveDays: { date: string; counts: Counts }[];
  goalCompletionEvents: number;
  distinctCompletedGoals: number;
  goals: Goal[];
};

export function getActivityReport(request: ReportRequest) {
  return productivityCommand<ActivityReport>("get_activity_report", { request });
}

export function exportActivityReport(request: ReportRequest) {
  return productivityCommand<string>("export_activity_report", { request });
}

const rateFormat = new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: 1 });

export function formatRate(value: number | null) {
  return value === null ? "—" : rateFormat.format(value / 100);
}
