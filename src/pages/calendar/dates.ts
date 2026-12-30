function utcDate(year: number, month: number, day: number) {
  const date = new Date(0);
  date.setUTCFullYear(year, month, day);
  return date;
}

function key(date: Date) {
  return date.toISOString().slice(0, 10);
}

export function todayKey(now = new Date()) {
  return key(utcDate(now.getFullYear(), now.getMonth(), now.getDate()));
}

function dateFromKey(value: string) {
  return new Date(`${value}T00:00:00Z`);
}

const labelOptions: Intl.DateTimeFormatOptions = { timeZone: "UTC" };
const dateLabel = new Intl.DateTimeFormat(undefined, { ...labelOptions, dateStyle: "full" });
const monthLabel = new Intl.DateTimeFormat(undefined, { ...labelOptions, month: "long", year: "numeric" });

export function formatDate(value: string) {
  return dateLabel.format(dateFromKey(value));
}

export function calendarMonth(value: string) {
  const date = dateFromKey(value);
  const year = date.getUTCFullYear();
  const month = date.getUTCMonth();
  const start = utcDate(year, month, 1);
  const end = utcDate(year, month + 1, 1);
  const length = utcDate(year, month + 1, 0).getUTCDate();
  return {
    start: key(start),
    end: key(end),
    label: monthLabel.format(start),
    leading: start.getUTCDay(),
    days: Array.from({ length }, (_, i) => key(utcDate(year, month, i + 1))),
  };
}

export function shiftMonth(value: string, offset: number) {
  const date = dateFromKey(value);
  const next = utcDate(date.getUTCFullYear(), date.getUTCMonth() + offset, 1);
  const year = next.getUTCFullYear();
  const month = next.getUTCMonth();
  // Keep both boundaries within the four-digit ISO date format.
  if (year < 1 || year > 9998) return null;
  const lastDay = utcDate(year, month + 1, 0).getUTCDate();
  return key(utcDate(year, month, Math.min(lastDay, date.getUTCDate())));
}

export function shiftDay(value: string, offset: number) {
  const date = dateFromKey(value);
  date.setUTCDate(date.getUTCDate() + offset);
  return key(date);
}
