import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { BookOpen, Plus } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../components/controls";
import { Badge, EmptyState, PageIntro, Panel } from "../../components/surfaces";
import { dayOrder, deleteActivity, type Activity } from "../../lib/journal";
import { ActivityEditor } from "./ActivityEditor";
import { calendarMonth, formatDate, todayKey } from "./dates";
import { MonthView } from "./MonthView";
import { useActivityDraft } from "./useActivityDraft";
import { useMonthActivities } from "./useMonthActivities";

export function CalendarPage({ active, addRequest, historyRevision, onChange }: { active: boolean; addRequest: number; historyRevision: number; onChange: () => void }) {
  const [selected, setSelected] = useState(todayKey);
  const [working, setWorking] = useState(false);
  const transition = useRef(false);
  const handledAddRequest = useRef(0);
  const [deleteId, setDeleteId] = useState<string>();
  const [operationError, setOperationError] = useState<string>();
  const month = calendarMonth(selected);
  const available = isTauri();
  const { result, patch, retry } = useMonthActivities(month.start, month.end, available, historyRevision);
  const onCommit = useCallback((activity: Activity) => {
    patch(activity.id, activity);
    onChange();
  }, [onChange, patch]);
  const journal = useActivityDraft(onCommit);
  const { draft, dirty, saving, flush, begin, discard } = journal;
  const seenHistoryRevision = useRef(historyRevision);
  useEffect(() => {
    if (seenHistoryRevision.current === historyRevision) return;
    seenHistoryRevision.current = historyRevision;
    if (!dirty && !saving && draft && !draft.isNew) discard();
  }, [historyRevision, dirty, saving, draft, discard]);

  const { entries, counts } = useMemo(() => {
    const counts = new Map<string, number>();
    const entries: Activity[] = [];
    if (result.state === "ready") {
      for (const activity of result.activities) {
        counts.set(activity.date, (counts.get(activity.date) ?? 0) + 1);
        if (activity.date === selected) entries.push(activity);
      }
    }
    entries.sort(dayOrder);
    return { entries, counts };
  }, [result, selected]);

  useEffect(() => {
    if (!available) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const windowHandle = getCurrentWindow();
    void windowHandle.listen<number>("notehelena://flush-journal", async ({ payload }) => {
      const saved = await flush();
      if (!saved) window.location.hash = "calendar";
      try {
        await invoke("finish_journal_close", { saved, request: payload });
      } catch {
        setOperationError("The close request expired. Try closing the window again.");
      }
    }).then(async (stop) => {
      if (disposed) {
        await stop();
        return;
      }
      unlisten = stop;
      await invoke("enable_journal_close");
    }).catch(() => setOperationError("Could not register the journal's close protection."));
    return () => { disposed = true; unlisten?.(); };
  }, [available, flush]);

  const afterSave = useCallback(async (action: () => void | Promise<void>) => {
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
  }, [flush]);

  useEffect(() => {
    if (!active || !available || working || handledAddRequest.current === addRequest) return;
    handledAddRequest.current = addRequest;
    void afterSave(() => {
      const today = todayKey();
      setDeleteId(undefined);
      setSelected(today);
      begin(today);
    });
  }, [active, addRequest, afterSave, available, begin, working]);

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
      onChange();
      if (draft?.input.id === id) journal.discard();
      setDeleteId(undefined);
    });
  }

  return (
    <>
      {!active && dirty && draft?.error && (
        <p role="alert" className="inline-alert mb-4">
          Journal changes are unsaved. <a href="#calendar" className="font-semibold underline">Return to the journal</a>.
        </p>
      )}
      <div hidden={!active}>
        <PageIntro>Calendar</PageIntro>
        <div className="calendar-spread">
          <MonthView month={month} today={todayKey()} selected={selected} counts={counts} select={select} busy={working} />
          <Panel aria-labelledby="journal-date" className="space-y-4 p-[clamp(1rem,2.5vw,1.75rem)]">
            <div className="section-rule items-start">
              <div>
                <p className="text-xs font-semibold tracking-wide text-muted">Daily journal</p>
                <h2 id="journal-date" className="section-title mt-2">{formatDate(selected)}</h2>
              </div>
              <Button variant="primary" disabled={!available || result.state !== "ready" || working} onClick={() => edit()}>
                <Plus aria-hidden="true" size={16} /> Add activity
              </Button>
            </div>
            {operationError && <p role="alert" className="inline-alert">{operationError}</p>}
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
              <p role="status" className="text-sm text-muted">Loading activities…</p>
            ) : result.state === "error" ? (
              <div className="space-y-2">
                <p role="alert" className="inline-alert">{result.message}</p>
                <Button onClick={retry}>Retry loading</Button>
              </div>
            ) : entries.length === 0 ? (
              <EmptyState icon={BookOpen} title="No activities for this date" description="Add an activity to start this day’s journal." />
            ) : (
              <ol className="ml-1 border-l border-strong-rule">
                {entries.map((activity) => (
                  <li key={activity.id} className="journal-entry record-marker space-y-2 pb-5 pl-4 last:pb-0" data-completed={activity.completed}>
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <h3 className="min-w-0 font-display text-[1.65rem] leading-tight">{activity.title}</h3>
                      <Badge>{activity.completed ? "Completed" : "Open"}</Badge>
                    </div>
                    <p className="text-sm text-muted">
                      {activity.startTime ? `${activity.startTime}–${activity.endTime}` : "All day"}
                       · {activity.category || "Uncategorized"}
                    </p>
                    {activity.description && <p className="whitespace-pre-wrap text-sm">{activity.description}</p>}
                    {deleteId === activity.id ? (
                      <div role="group" aria-label="Confirm activity deletion" className="inline-alert flex flex-wrap items-center gap-2">
                        <p className="min-w-0 grow">Delete this activity?</p>
                        <Button variant="danger" disabled={working} onClick={() => remove(activity.id)}>Confirm delete</Button>
                        <Button disabled={working} variant="ghost" onClick={() => setDeleteId(undefined)}>Cancel</Button>
                      </div>
                    ) : (
                      <div className="flex gap-2">
                        <Button disabled={working} variant="secondary" onClick={() => edit(activity)}>Edit</Button>
                        <Button disabled={working} variant="ghost" onClick={() => setDeleteId(activity.id)}>Delete</Button>
                      </div>
                    )}
                  </li>
                ))}
              </ol>
            )}
          </Panel>
        </div>
      </div>
    </>
  );
}
