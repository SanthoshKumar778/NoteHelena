import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { listActivities, type Activity } from "./journal";

export type JournalOverview =
  | { status: "loading" | "desktop" }
  | { status: "error"; message: string }
  | { status: "ready"; entries: Activity[] };

export function useJournalOverview(start: string, end: string, active: boolean, revision: number) {
  const [result, setResult] = useState<JournalOverview>({ status: isTauri() ? "loading" : "desktop" });
  const [retryCount, setRetryCount] = useState(0);

  useEffect(() => {
    if (!active || !isTauri()) return;

    let current = true;
    setResult({ status: "loading" });
    listActivities(start, end).then(
      (entries) => { if (current) setResult({ status: "ready", entries }); },
      (error: Error) => { if (current) setResult({ status: "error", message: error.message }); },
    );

    return () => { current = false; };
  }, [active, start, end, revision, retryCount]);

  return { result, retry: () => setRetryCount((count) => count + 1) };
}

export function dayOrder(a: Activity, b: Activity) {
  return a.startTime.localeCompare(b.startTime) || a.createdAt - b.createdAt || a.id.localeCompare(b.id);
}

export function newestFirst(a: Activity, b: Activity) {
  return b.date.localeCompare(a.date) || dayOrder(a, b);
}

export function countCompleted(entries: readonly Activity[]) {
  return entries.filter((entry) => entry.completed).length;
}
