import { isTauri } from "@tauri-apps/api/core";
import { useActivityGuard, useActivityLeave } from "../../lib/activityLeave";
import { BookOpen, Plus } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "../../components/controls";
import { Badge, EmptyState, PageIntro, Panel } from "../../components/surfaces";
import { deleteActivity, type Activity } from "../../lib/journal";
import { ActivityEditor } from "./ActivityEditor";
import { calendarMonth, formatDate, todayKey } from "./dates";
import { MonthView } from "./MonthView";
import { useActivityDraft } from "./useActivityDraft";
import { useMonthActivities } from "./useMonthActivities";

export function CalendarPage({ active, addRequest, historyRevision, onChange }: { active: boolean; addRequest: number; historyRevision: number; onChange: () => void }) {
  const [selected, setSelected] = useState(todayKey);
  const [working, setWorking] = useState(false);
  const transition = useRef(false);
  const [queuedDate, setQueuedDate] = useState<string>();
  const handledAddRequest = useRef(0);
  const [deleteId, setDeleteId] = useState<string>();
  const journalHeading = useRef<HTMLHeadingElement>(null);
  const cancelDelete = useRef<HTMLButtonElement>(null);
  const deleteRow = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (deleteId) cancelDelete.current?.focus();
    else if (deleteRow.current) {
      (deleteRow.current.querySelector<HTMLButtonElement>("[data-delete-activity]") ?? journalHeading.current)?.focus();
      deleteRow.current = null;
    }
  }, [deleteId]);

  const [operationError, setOperationError] = useState<string>();
  const month = calendarMonth(selected);
  const available = isTauri();
  const { result, counts, retry } = useMonthActivities(month.start, month.end, selected, active && available, historyRevision);
  const onCommit = useCallback(() => {
    retry();
    onChange();
  }, [onChange, retry]);
  const journal = useActivityDraft(onCommit);
  const { draft, dirty, saving, flush, begin, discard, discardAfterWrite, isDirty } = journal;
  const { confirm, prompting } = useActivityLeave();
  useActivityGuard(active, { isDirty, flush, discard: discardAfterWrite });
  const seenHistoryRevision = useRef(historyRevision);
  useEffect(() => {
    if (seenHistoryRevision.current === historyRevision) return;
    seenHistoryRevision.current = historyRevision;
    if (!dirty && !saving && draft && draft.revision !== null) discard();
  }, [historyRevision, dirty, saving, draft, discard]);

  const entries = result.state === "ready" ? result.activities : [];

  async function afterSave(action: () => void | Promise<void>, leaving = false) {
    if (transition.current) return;
    transition.current = true;
    setWorking(true);
    setOperationError(undefined);
    try {
      if (await (leaving ? confirm({ isDirty, flush, discard: discardAfterWrite }) : flush())) await action();
    } catch (error) {
      setOperationError(error instanceof Error ? error.message : "The journal operation failed. Try again.");
    } finally {
      transition.current = false;
      setWorking(false);
    }
  }

  const quickAddPending = queuedDate !== undefined || handledAddRequest.current !== addRequest;
  useEffect(() => {
    if (!active || !available || working || prompting || saving || isDirty() ||
        (!queuedDate && handledAddRequest.current === addRequest)) return;
    const date = handledAddRequest.current !== addRequest ? todayKey() : queuedDate;
    if (!date) return;
    setDeleteId(undefined);
    setSelected(date);
    begin(date);
    setQueuedDate(undefined);
    handledAddRequest.current = addRequest;
  }, [active, addRequest, available, begin, dirty, isDirty, prompting, queuedDate, saving, working]);

  function select(date: string) {
    if (date === selected) return;
    void afterSave(() => {
      journal.discard();
      setDeleteId(undefined);
      setSelected(date);
    }, true);
  }

  function edit(activity: Activity) {
    void afterSave(() => {
      setDeleteId(undefined);
      journal.begin(selected, activity);
    }, true);
  }

  function remove(id: string) {
    void afterSave(async () => {
      await deleteActivity(id);
      deleteRow.current = null;
      journalHeading.current?.focus();
      retry();
      onChange();
      if (draft?.fields.input.id === id) journal.discard();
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
                <h2 id="journal-date" ref={journalHeading} tabIndex={-1} className="section-title mt-2">{formatDate(selected)}</h2>
              </div>
              <Button variant="primary" disabled={!available || result.state !== "ready" || working} onClick={() => setQueuedDate(selected)}>
                <Plus aria-hidden="true" size={16} /> Add activity
              </Button>
            </div>
            {quickAddPending && dirty && <p role="status" className="text-sm text-muted">Quick add will open after you save or discard this draft.</p>}
            {operationError && <p role="alert" className="inline-alert">{operationError}</p>}
            {draft && (
              <ActivityEditor
                key={draft.fields.input.id} input={draft.fields.input} change={journal.change}
                close={() => { void afterSave(() => { journal.discard(); }); }} discard={journal.discard}
                saving={saving} dirty={dirty} isNew={draft.revision === null} error={draft.error} busy={working}
                conflict={draft.conflict} resolveConflict={journal.resolveConflict}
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
                      <Badge>{activity.completed ? "Completed" : "Pending"}</Badge>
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
                        <Button ref={cancelDelete} disabled={working} variant="ghost" onClick={() => setDeleteId(undefined)}>Cancel</Button>
                      </div>
                    ) : (
                      <div className="flex gap-2">
                        <Button disabled={working} variant="secondary" onClick={() => edit(activity)}>Edit</Button>
                        <Button disabled={working} variant="ghost" data-delete-activity onClick={(event) => {
                          deleteRow.current = event.currentTarget.closest("li");
                          setDeleteId(activity.id);
                        }}>Delete</Button>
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
