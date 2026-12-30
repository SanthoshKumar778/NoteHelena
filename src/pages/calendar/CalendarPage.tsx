import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { BookOpen, Plus } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../components/controls";
import { Badge, Card, EmptyState } from "../../components/surfaces";
import { deleteActivity, type Activity } from "../../lib/journal";
import { ActivityEditor } from "./ActivityEditor";
import { calendarMonth, formatDate, todayKey } from "./dates";
import { MonthView } from "./MonthView";
import { useActivityDraft } from "./useActivityDraft";
import { useMonthActivities } from "./useMonthActivities";

export function CalendarPage({ active }: { active: boolean }) {
  const [selected, setSelected] = useState(todayKey);
  const [working, setWorking] = useState(false);
  const transition = useRef(false);
  const [deleteId, setDeleteId] = useState<string>();
  const [operationError, setOperationError] = useState<string>();
  const month = calendarMonth(selected);
  const available = isTauri();
  const { result, patch, retry } = useMonthActivities(month.start, month.end, available);
  const journal = useActivityDraft(useCallback((activity: Activity) => patch(activity.id, activity), [patch]));
  const { draft, dirty, saving, flush } = journal;

  const { entries, counts } = useMemo(() => {
    const counts = new Map<string, number>();
    const entries: Activity[] = [];
    if (result.state === "ready") {
      for (const activity of result.activities) {
        counts.set(activity.date, (counts.get(activity.date) ?? 0) + 1);
        if (activity.date === selected) entries.push(activity);
      }
    }
    entries.sort((a, b) =>
      a.startTime.localeCompare(b.startTime) || a.createdAt - b.createdAt || a.id.localeCompare(b.id),
    );
    return { entries, counts };
  }, [result, selected]);

  useEffect(() => {
    if (!available) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const windowHandle = getCurrentWindow();
    void windowHandle.onCloseRequested(async (event) => {
      if (!await flush()) {
        event.preventDefault();
        window.location.hash = "calendar";
      }
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    }).catch(console.error);
    return () => { disposed = true; unlisten?.(); };
  }, [available, flush]);

  async function afterSave(action: () => void | Promise<void>) {
    if (transition.current) return;
    transition.current = true;
    setWorking(true);
    setOperationError(undefined);
    try {
      if (await flush()) await action();
    } catch (error) {
      setOperationError(error instanceof Error ? error.message : "The journal operation failed. Try again.");
    } finally {
      transition.current = false;
      setWorking(false);
    }
  }

  function select(date: string) {
    if (date === selected) return;
    void afterSave(() => {
      journal.discard();
      setDeleteId(undefined);
      setSelected(date);
    });
  }

  function edit(activity?: Activity) {
    void afterSave(() => {
      setDeleteId(undefined);
      journal.begin(selected, activity);
    });
  }

  function remove(id: string) {
    void afterSave(async () => {
      await deleteActivity(id);
      patch(id, null);
      if (draft?.input.id === id) journal.discard();
      setDeleteId(undefined);
    });
  }

  return (
    <>
      {!active && dirty && draft?.error && (
        <p role="alert" className="mb-4 rounded-control border border-error p-3 text-sm text-error">
          Journal changes are unsaved. <a href="#calendar" className="font-semibold underline">Return to the journal</a>.
        </p>
      )}
      <div hidden={!active}>
        <div className="grid items-start gap-4 @4xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
          <MonthView month={month} today={todayKey()} selected={selected} counts={counts} select={select} busy={working} />
          <Card aria-labelledby="journal-date" className="space-y-4 p-4 @lg:p-5">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div>
                <p className="text-sm font-medium text-muted-ink">Daily journal</p>
                <h2 id="journal-date" className="mt-1 font-display text-xl text-forest">{formatDate(selected)}</h2>
              </div>
              <Button variant="primary" disabled={!available || result.state !== "ready" || working} onClick={() => edit()}>
                <Plus aria-hidden="true" size={16} /> Add activity
              </Button>
            </div>
            {operationError && <p role="alert" className="text-sm text-error">{operationError}</p>}
            {draft && (
              <ActivityEditor
                key={draft.input.id} input={draft.input} change={journal.change}
                close={() => { void afterSave(journal.discard); }} discard={journal.discard}
                saving={saving} dirty={dirty} isNew={draft.isNew} error={draft.error} busy={working}
              />
            )}
            {!available ? (
              <EmptyState icon={BookOpen} title="Desktop storage required" description="Open NoteHelena on your desktop to view and edit journal activities." />
            ) : result.state === "loading" ? (
              <p role="status" className="text-sm text-muted-ink">Loading activities…</p>
            ) : result.state === "error" ? (
              <div className="space-y-2">
                <p role="alert" className="text-sm text-error">{result.message}</p>
                <Button onClick={retry}>Retry loading</Button>
              </div>
            ) : entries.length === 0 ? (
              <EmptyState icon={BookOpen} title="No activities for this date" description="Add an activity to start this day’s journal." />
            ) : (
              <ul className="divide-y divide-line">
                {entries.map((activity) => (
                  <li key={activity.id} className="space-y-2 break-words py-3 first:pt-0 last:pb-0">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <h3 className="min-w-0 font-semibold">{activity.title}</h3>
                      <Badge>{activity.completed ? "Completed" : "Open"}</Badge>
                    </div>
                    <p className="text-sm text-muted-ink">
                      {activity.startTime ? `${activity.startTime}–${activity.endTime}` : "All day"}
                       · {activity.category || "Uncategorized"}
                    </p>
                    {activity.description && <p className="whitespace-pre-wrap text-sm">{activity.description}</p>}
                    {deleteId === activity.id ? (
                      <div className="flex flex-wrap items-center gap-2">
                        <p className="text-sm text-error">Delete this activity?</p>
                        <Button disabled={working} onClick={() => remove(activity.id)}>Confirm delete</Button>
                        <Button disabled={working} variant="ghost" onClick={() => setDeleteId(undefined)}>Cancel</Button>
                      </div>
                    ) : (
                      <div className="flex gap-2">
                        <Button disabled={working} onClick={() => edit(activity)}>Edit</Button>
                        <Button disabled={working} variant="ghost" onClick={() => setDeleteId(activity.id)}>Delete</Button>
                      </div>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </Card>
        </div>
      </div>
    </>
  );
}
