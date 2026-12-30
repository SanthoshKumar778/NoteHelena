import type { ReportGrain } from "../../lib/reports";
import { calendarMonth, shiftDay, shiftMonth } from "../calendar/dates";

export const firstReportDate = "0002-01-01";

const dateLabel = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });

export function startOfPeriod(date: string, grain: ReportGrain) {
  if (grain === "year") return `${date.slice(0, 4)}-01-01`;
  if (grain === "month") return calendarMonth(date).start;
  if (grain === "week") return shiftDay(date, -new Date(`${date}T00:00:00Z`).getUTCDay());
  return date;
}

export function shiftPeriod(date: string, grain: ReportGrain, direction: -1 | 1) {
  const shifted = grain === "year" || grain === "month" ?
    shiftMonth(date, direction * (grain === "year" ? 12 : 1)) :
    shiftDay(date, direction * (grain === "week" ? 7 : 1));
  return shifted && shifted >= firstReportDate && shifted < "9999-01-01" ? shifted : null;
}

export function formatPeriod({ start, lastDay }: { start: string; lastDay: string }) {
  const from = new Date(`${start}T00:00:00Z`);
  const through = new Date(`${lastDay}T00:00:00Z`);
  return start === lastDay ? dateLabel.format(from) : dateLabel.formatRange(from, through);
}

export function daysInclusive(start: string, end: string) {
  return (Date.parse(end) - Date.parse(start)) / 86_400_000 + 1;
}
