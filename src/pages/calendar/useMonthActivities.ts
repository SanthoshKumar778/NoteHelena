import { useCallback, useEffect, useRef, useState } from "react";
import { listActivities, type Activity } from "../../lib/journal";

type MonthResult =
  | { start: string; state: "loading" }
  | { start: string; state: "error"; message: string }
  | { start: string; state: "ready"; end: string; activities: Activity[] };

export function useMonthActivities(start: string, end: string, available: boolean, historyRevision: number) {
  const [result, setResult] = useState<MonthResult>({ start, state: "loading" });
  const [revision, setRevision] = useState(0);
  const pendingChanges = useRef<Map<string, Activity | null> | null>(null);

  useEffect(() => {
    if (!available) return;

    let watching = true;
    const changes = new Map<string, Activity | null>();
    pendingChanges.current = changes;
    setResult({ start, state: "loading" });

    listActivities(start, end).then(
      (activities) => {
        if (!watching) return;
        const merged = new Map(activities.map((activity) => [activity.id, activity]));
        for (const [id, activity] of changes) {
          if (activity && activity.date >= start && activity.date < end) merged.set(id, activity);
          else merged.delete(id);
        }
        setResult({ start, end, state: "ready", activities: [...merged.values()] });
      },
      (error: Error) => {
        if (watching) setResult({ start, state: "error", message: error.message });
      },
    ).finally(() => {
      if (pendingChanges.current === changes) pendingChanges.current = null;
    });

    return () => {
      watching = false;
      if (pendingChanges.current === changes) pendingChanges.current = null;
    };
  }, [available, start, end, revision, historyRevision]);

  const patch = useCallback((id: string, activity: Activity | null) => {
    pendingChanges.current?.set(id, activity);
    setResult((current) => {
      if (current.state !== "ready") return current;
      const activities = current.activities.filter((entry) => entry.id !== id);
      if (activity && activity.date >= current.start && activity.date < current.end) activities.push(activity);
      return { ...current, activities };
    });
  }, []);

  return {
    result: result.start === start ? result : { start, state: "loading" as const },
    patch,
    retry: () => setRevision((i) => i + 1),
  };
}
