import { Button } from "../../components/controls";
import type { ActivityInput } from "../../lib/journal";

const field = "w-full min-w-0 rounded-control border border-line bg-ivory px-3 py-2 text-sm text-ink";
const label = "grid gap-1 text-sm font-medium";

export function ActivityEditor({
  input, change, close, discard, busy, saving, dirty, isNew, error,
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
}) {
  const status = saving ? "Saving…" : dirty ? "Unsaved changes" : isNew ? "New draft" : "Saved";
  return (
    <form
      className="space-y-3 rounded-panel border border-line bg-cream p-3"
      onSubmit={(event) => { event.preventDefault(); close(); }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="font-semibold">{isNew ? "New activity" : "Edit activity"}</h3>
        {!error && <span role="status" className="text-xs text-muted-ink">{status}</span>}
      </div>
      {error && <p role="alert" className="text-sm text-error">{error}</p>}
      <fieldset disabled={busy} className="min-w-0 space-y-3">
        <label className={label}>
          Title
          <input autoFocus required maxLength={160} value={input.title} className={field}
            onChange={(event) => change({ title: event.target.value })} />
        </label>
        <label className={label}>
          Description
          <textarea rows={3} maxLength={10000} value={input.description} className={field}
            onChange={(event) => change({ description: event.target.value })} />
        </label>
        <div className="grid gap-3 min-[720px]:grid-cols-2">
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
        <p className="text-xs text-muted-ink">Leave both times blank for an all-day activity. Timed activities use {input.timeZone}.</p>
        <label className="flex items-center gap-2 text-sm font-medium">
          <input type="checkbox" checked={input.completed} className="size-4 accent-accent"
            onChange={(event) => change({ completed: event.target.checked })} />
          Completed
        </label>
      </fieldset>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" variant="primary" disabled={busy || (!dirty && isNew)}>
          {error ? "Retry and close" : dirty ? "Save and close" : "Close editor"}
        </Button>
        {(dirty || isNew) && <Button disabled={busy || saving} onClick={discard}>{dirty ? "Discard unsaved changes" : "Cancel draft"}</Button>}
      </div>
    </form>
  );
}
