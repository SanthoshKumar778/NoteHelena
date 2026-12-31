import { ArrowRight, History, List, ListTree, SearchX } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../components/controls";
import { Badge, EmptyState, PageIntro } from "../components/surfaces";
import { historyOptions, type HistoricalActivity, type HistoryFilter } from "../lib/history";
import { deleteActivity } from "../lib/journal";
import { useProductivityQuery } from "../lib/productivity";
import { useMutation } from "../lib/useMutation";
import { formatDate } from "./calendar/dates";
import { HistoryEditor } from "./history/HistoryEditor";
import { HistoryFilters, initialFilters } from "./history/HistoryFilters";
import { TagManager } from "./history/TagManager";
import { useHistorySearch } from "./history/useHistorySearch";

const stamp = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

function dateGroups(records: HistoricalActivity[]) {
  const groups: { date: string; records: HistoricalActivity[] }[] = [];
  for (const record of records) {
    const previous = groups.at(-1);
    if (previous?.date === record.activity.date) previous.records.push(record);
    else groups.push({ date: record.activity.date, records: [record] });
  }
  return groups;
}

export function ActivityHistory({ active, revision, onChange }: {
  active: boolean; revision: number; onChange: () => void;
}) {
  const [filter, setFilter] = useState<HistoryFilter>(initialFilters);
  const [view, setView] = useState<"timeline" | "list">("timeline");
  const [editing, setEditing] = useState<HistoricalActivity>();
  const [openId, setOpenId] = useState<string>();
  const [deleteId, setDeleteId] = useState<string>();
  const options = useProductivityQuery(historyOptions, active, revision);
  const choices = options.latest ?? { categories: [], tags: [] };
  const search = useHistorySearch(filter, active, revision);
  const { busy, error, run } = useMutation(onChange);
  const tagMutation = useMutation(onChange);
  const groups = useMemo(() => dateGroups(search.records), [search.records]);
  const isTimeline = view === "timeline";
  const filtered = Boolean(filter.search.trim() || filter.start || filter.end || filter.category !== null ||
    filter.completed !== null || filter.tagIds.length);

  const heading = useRef<HTMLHeadingElement>(null);
  const cancelDelete = useRef<HTMLButtonElement>(null);
  const deleteTrigger = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (deleteId) cancelDelete.current?.focus();
    else if (deleteTrigger.current) {
      (deleteTrigger.current.querySelector<HTMLButtonElement>("[data-delete-activity]") ?? heading.current)?.focus();
      deleteTrigger.current = null;
    }
  }, [deleteId]);

  async function remove(id: string) {
    if (await run(() => deleteActivity(id))) {
      deleteTrigger.current = null;
      heading.current?.focus();
      setDeleteId(undefined);
      if (openId === id) setOpenId(undefined);
    }
  }

  return (
    <div hidden={!active}>
      <PageIntro>Activity <em>history</em></PageIntro>
      <section className="history-spread" aria-labelledby="history-heading">
        <div className="section-rule">
          <h2 id="history-heading" ref={heading} tabIndex={-1} className="section-title">Journal archive</h2>
          <a href="#calendar" className="ui-text-link">Open calendar <ArrowRight aria-hidden="true" size={14} /></a>
        </div>
        {!search.available ? (
          <EmptyState icon={History} title="Desktop storage required" description="Open NoteHelena on your desktop to search your saved activities." />
        ) : (
          <>
            <div className="history-tools">
              <HistoryFilters filter={filter} options={choices} onChange={setFilter} />
              {options.result.status === "error" && (
                <div className="space-y-2">
                  <p role="alert" className="inline-alert">{options.result.message}</p>
                  <Button onClick={options.retry}>Retry loading filters</Button>
                </div>
              )}
              <div hidden={Boolean(editing)}>
                <TagManager tags={choices.tags} mutation={tagMutation} onDeleted={(id) => {
                  setFilter((current) => ({ ...current, tagIds: current.tagIds.filter((tag) => tag !== id) }));
                }} />
              </div>
            </div>
            {editing && (
              <HistoryEditor active={active} key={editing.activity.id} record={editing} tags={choices.tags}
                cancel={() => setEditing(undefined)} saved={onChange} />
            )}
            <section aria-label="Activity results" className="min-w-0 space-y-4">
              <div className="section-rule">
                <p role="status" className="text-sm text-muted">
                  {search.loading ? "Loading activities…" : search.records.length > 0 &&
                    `${search.records.length} ${search.records.length === 1 ? "activity" : "activities"} shown`}
                </p>
                <div className="flex flex-wrap gap-1" role="group" aria-label="History layout">
                  <Button aria-pressed={isTimeline} variant={isTimeline ? "primary" : "ghost"} onClick={() => setView("timeline")}>
                    <ListTree aria-hidden="true" size={16} /> Timeline
                  </Button>
                  <Button aria-pressed={!isTimeline} variant={!isTimeline ? "primary" : "ghost"} onClick={() => setView("list")}>
                    <List aria-hidden="true" size={16} /> List
                  </Button>
                </div>
              </div>
              {search.error && <div className="space-y-2">
                <p role="alert" className="inline-alert">{search.error}</p>
                <Button onClick={search.refresh}>Retry loading</Button>
              </div>}
              {error && <p role="alert" className="inline-alert">{error}</p>}
              {!search.loading && !search.error && groups.length === 0 && (
                filtered ? <EmptyState icon={SearchX} title="No matching activities" description="Try a shorter search or change the filters." /> :
                  <EmptyState icon={History} title="No saved activities" description="Activities you save in the daily journal will appear here." />
              )}
              {groups.map(({ date, records }) => (
                <section key={records[0].activity.id} className={isTimeline ? "history-date-spread" : "paper-panel min-w-0 overflow-hidden"}>
                  <h3 className={isTimeline ? "history-date" : "border-b border-rule bg-wash px-4 py-2 text-sm font-semibold"}>
                    <time dateTime={date}>{formatDate(date)}</time>
                  </h3>
                  <ol className={isTimeline ? "ml-1 min-w-0 border-l border-strong-rule" : "min-w-0 divide-y divide-rule"}>
                    {records.map(({ activity, tags }) => (
                      <li key={activity.id} data-completed={activity.completed} aria-label={activity.title}
                        className={isTimeline ? "record-marker min-w-0 space-y-2 pb-5 pl-4 last:pb-1" : "min-w-0 space-y-2 px-4 py-3"}>
                        <div className="flex flex-wrap items-start justify-between gap-2">
                          <h4 className={isTimeline ? "font-display text-2xl wrap-anywhere" : "font-semibold wrap-anywhere"}>{activity.title}</h4>
                          <Badge>{activity.completed ? "Completed" : "Pending"}</Badge>
                        </div>
                        <p className="text-sm text-muted wrap-anywhere">
                          {activity.startTime ? `${activity.startTime}–${activity.endTime}` : "All day"} · {activity.category || "Uncategorized"}
                        </p>
                        {activity.description && <p className="text-sm wrap-anywhere whitespace-pre-wrap">{activity.description}</p>}
                        {tags.length > 0 && <ul aria-label="Assigned tags" className="flex flex-wrap gap-1.5">
                          {tags.map((tag) => <li key={tag.id} className="min-w-0 max-w-full">
                            <span className="inline-block max-w-full rounded-control border border-rule px-2 py-0.5 text-xs text-muted wrap-anywhere">{tag.name}</span>
                          </li>)}
                        </ul>}
                        {deleteId === activity.id ? (
                          <div role="group" aria-label="Confirm activity deletion" className="inline-alert flex flex-wrap items-center gap-2">
                            <p className="grow">Delete “{activity.title}”?</p>
                            <Button variant="danger" disabled={busy} onClick={() => { void remove(activity.id); }}>Confirm delete activity</Button>
                            <Button ref={cancelDelete} disabled={busy} onClick={() => setDeleteId(undefined)}>Cancel</Button>
                          </div>
                        ) : (
                          <div className="flex flex-wrap gap-1">
                            <Button variant="ghost" aria-expanded={openId === activity.id}
                              onClick={() => setOpenId(openId === activity.id ? undefined : activity.id)}>
                              {openId === activity.id ? "Close details" : "Open details"}
                            </Button>
                            <Button variant="ghost" disabled={Boolean(editing) || busy || tagMutation.busy}
                              onClick={() => { setDeleteId(undefined); setEditing({ activity, tags }); }}>Edit</Button>
                            <Button variant="ghost" disabled={Boolean(editing) || busy || tagMutation.busy}
                              data-delete-activity onClick={(event) => {
                                deleteTrigger.current = event.currentTarget.closest("li");
                                setDeleteId(activity.id);
                              }}>Delete</Button>
                          </div>
                        )}
                        {openId === activity.id && (
                          <dl className="soft-inset grid gap-2 p-3 text-sm @lg:grid-cols-2">
                            <div><dt className="font-semibold">Recorded</dt><dd>{stamp.format(activity.createdAt)}</dd></div>
                            <div><dt className="font-semibold">Last edited</dt><dd>{stamp.format(activity.updatedAt)}</dd></div>
                            {activity.timeZone && <div><dt className="font-semibold">Time zone</dt><dd>{activity.timeZone}</dd></div>}
                          </dl>
                        )}
                      </li>
                    ))}
                  </ol>
                </section>
              ))}
              {search.nextError && <p role="alert" className="inline-alert">{search.nextError}</p>}
              {search.next && <Button disabled={search.fetching} onClick={() => { void search.loadMore(); }}>
                {search.fetching ? "Loading more…" : search.nextError ? "Retry loading more" : "Load more activities"}
              </Button>}
            </section>
          </>
        )}
      </section>
    </div>
  );
}
