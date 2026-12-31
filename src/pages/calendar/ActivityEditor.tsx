import { useRef, type ReactNode } from "react";
import { Button } from "../../components/controls";
import type { ActivityConflict, ActivityInput } from "../../lib/journal";

const field = "entry-field";
const label = "grid min-w-0 gap-1.5 text-sm font-medium";

export function ActivityEditor({
  input, change, close, discard, busy, saving, dirty, isNew, error, conflict, resolveConflict, children,
}: {
  input: ActivityInput;
  change: (patch: Partial<ActivityInput>) => void;
  close: () => void;
  discard: () => void;
  busy: boolean;
  saving: boolean;
  dirty: boolean;
  isNew: boolean;
  error?: string;
  conflict?: ActivityConflict;
  resolveConflict?: (action: "reload" | "merge") => void;
  children?: ReactNode;
}) {
  const title = useRef<HTMLInputElement>(null);
  const status = saving ? "Saving…" : dirty ? "Unsaved changes" : isNew ? "New draft" : "Saved";
  return (
    <form
      className="soft-inset space-y-3.5 p-3.5"
      onSubmit={(event) => { event.preventDefault(); close(); }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="font-display text-2xl">{isNew ? "New activity" : "Edit activity"}</h3>
        {!error && <span role="status" className="text-xs text-muted">{status}</span>}
      </div>
      {error && <p role="alert" className="inline-alert">{error}</p>}
      {conflict && (
        <section aria-label="Activity edit conflict" className="space-y-2">
          <p className="text-sm">Your draft is intact. Reload discards it. Merge and retry keeps the fields you changed, including any fields both editors changed, and uses the saved values for the rest.</p>
          <div className="flex flex-wrap gap-2">
            <Button onClick={() => resolveConflict?.("reload")}>Reload saved version</Button>
            <Button onClick={() => title.current?.focus()}>Keep editing</Button>
            <Button variant="primary" onClick={() => resolveConflict?.("merge")}>Merge and retry</Button>
          </div>
        </section>
      )}
      <fieldset disabled={busy} className="min-w-0 space-y-3">
        <label className={label}>
          Title
          <input ref={title} autoFocus required maxLength={160} value={input.title} className={field}
            onChange={(event) => change({ title: event.target.value })} />
        </label>
        <label className={label}>
          Description
          <textarea rows={3} maxLength={10000} value={input.description} className={field}
            onChange={(event) => change({ description: event.target.value })} />
        </label>
        <div className="journal-form-grid">
          <label className={label}>
            Category
            <input maxLength={80} value={input.category} className={field}
              onChange={(event) => change({ category: event.target.value })} />
          </label>
          <label className={label}>
            Date
            <input type="date" required min="0001-01-01" max="9998-12-31" value={input.date} className={field}
              onChange={(event) => change({ date: event.target.value })} />
          </label>
          <label className={label}>
            Start time
            <input type="time" value={input.startTime} className={field}
              onChange={(event) => change({ startTime: event.target.value })} />
          </label>
          <label className={label}>
            End time
            <input type="time" value={input.endTime} className={field}
              onChange={(event) => change({ endTime: event.target.value })} />
          </label>
        </div>
        <p className="text-xs text-muted">Leave both times blank for an all-day activity. Timed activities use {input.timeZone}.</p>
        <label className="flex items-center gap-2 text-sm font-medium">
          <input type="checkbox" checked={input.completed} className="size-4"
            onChange={(event) => change({ completed: event.target.checked })} />
          Completed
        </label>
        {children}
      </fieldset>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" variant="primary" disabled={busy || Boolean(conflict) || (!dirty && isNew)}>
          {error ? "Retry and close" : dirty ? "Save and close" : "Close editor"}
        </Button>
        {(dirty || isNew) && <Button disabled={busy || saving} onClick={discard}>{dirty ? "Discard unsaved changes" : "Cancel draft"}</Button>}
      </div>
    </form>
  );
}
