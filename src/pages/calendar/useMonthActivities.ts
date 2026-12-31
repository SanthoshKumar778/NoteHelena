import { useCallback, useEffect, useMemo, useState } from "react";
import { dayOrder, getCalendarWindow, type Activity } from "../../lib/journal";

type CalendarResult =
  | { state: "loading" }
  | { state: "error"; day: string; message: string }
  | { state: "ready"; day: string; start: string; counts: [string, number][]; activities: Activity[] };

export function useMonthActivities(start: string, end: string, day: string, active: boolean, historyRevision: number) {
  const [result, setResult] = useState<CalendarResult>({ state: "loading" });
  const [revision, setRevision] = useState(0);
  const retry = useCallback(() => setRevision((current) => current + 1), []);
  const counts = useMemo(() => new Map(
    result.state === "ready" && result.start === start ? result.counts : [],
  ), [result, start]);

  useEffect(() => {
    if (!active) return;
    let current = true;
    getCalendarWindow(start, end, day).then(
      (window) => {
        if (current) setResult({ state: "ready", day, start, counts: window.counts, activities: window.activities.sort(dayOrder) });
      },
      (error: Error) => {
        if (current) setResult({ state: "error", day, message: error.message });
      },
    );
    return () => { current = false; };
  }, [active, start, end, day, revision, historyRevision]);

  return {
    result: result.state !== "loading" && result.day === day ? result : { state: "loading" as const },
    counts,
    retry,
  };
}
