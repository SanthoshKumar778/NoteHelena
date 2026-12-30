import { BookOpen } from "lucide-react";
import type { ReactNode } from "react";
import type { Activity } from "../lib/journal";
import type { JournalOverview } from "../lib/journalOverview";
import { recorded, type Counts } from "../lib/productivity";
import { formatDate } from "../pages/calendar/dates";
import { Button } from "./controls";
import { Badge, EmptyState } from "./surfaces";

export function JournalPreview({
  result, retry, children,
}: { result: JournalOverview; retry: () => void; children: (entries: Activity[]) => ReactNode }) {
  if (result.status === "ready") return children(result.entries);
  if (result.status === "desktop") {
    return <EmptyState icon={BookOpen} title="Desktop journal" description="Open NoteHelena on your desktop to see your saved activities." />;
  }
  if (result.status === "error") {
    return (
      <div className="space-y-3 py-3">
        <p role="alert" className="inline-alert">{result.message}</p>
        <Button onClick={retry}>Retry loading</Button>
      </div>
    );
  }
  return <p role="status" className="py-4 text-sm text-muted">Loading journal activities…</p>;
}

export function ActivityPreviewList({
  entries, showDate = false,
}: { entries: readonly Activity[]; showDate?: boolean }) {
  return (
    <ol className="ml-1 border-l border-strong-rule">
      {entries.map((entry) => (
        <li key={entry.id} className="record-marker journal-entry pb-4.5 pl-4 last:pb-0" data-completed={entry.completed}>
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <p className="min-w-0 font-medium">{entry.title}</p>
            <Badge>{entry.completed ? "Completed" : "Pending"}</Badge>
          </div>
          <p className="mt-1 text-sm text-muted">
            {showDate ? formatDate(entry.date) : entry.startTime ? `${entry.startTime}–${entry.endTime}` : "All day"}
            {entry.category && ` · ${entry.category}`}
          </p>
        </li>
      ))}
    </ol>
  );
}

export function CompletionLine({ label, counts }: { label: string; counts: Counts }) {
  const total = recorded(counts);
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-baseline justify-between gap-1">
        <h3 className="text-sm font-semibold">{label}</h3>
        <p className="text-xs text-muted">
          {total ? `${counts.completed} of ${total} completed` : "No activities to chart"}
        </p>
      </div>
      {total > 0 ? (
        <progress
          aria-label={`${label} activity completion`}
          className="progress-meter block"
          max={total}
          value={counts.completed}
        />
      ) : <div aria-hidden="true" className="h-1 border-t border-dashed border-strong-rule" />}
    </div>
  );
}
