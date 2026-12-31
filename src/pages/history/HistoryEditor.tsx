import { useCallback, useEffect, useRef } from "react";
import type { HistoricalActivity, Tag } from "../../lib/history";
import { useActivityGuard } from "../../lib/activityLeave";
import { ActivityEditor } from "../calendar/ActivityEditor";
import { useActivityDraft } from "../calendar/useActivityDraft";
import { TagChoices } from "./HistoryFilters";

export function HistoryEditor({ active, record, tags, cancel, saved }: {
  active: boolean; record: HistoricalActivity; tags: Tag[]; cancel: () => void; saved: () => void;
}) {
  const journal = useActivityDraft(saved, "history", record);
  const { draft, dirty, saving } = journal;
  const section = useRef<HTMLElement>(null);
  const cancelRef = useRef(cancel);
  cancelRef.current = cancel;
  const discard = journal.discardAfterWrite;
  const leaveDiscard = useCallback(async () => {
    if (!await discard()) return false;
    cancelRef.current();
    return true;
  }, [discard]);
  useActivityGuard(active, { ...journal, discard: leaveDiscard });
  useEffect(() => {
    section.current?.scrollIntoView({ block: "nearest" });
  }, []);

  // The close/navigation guard can discard the draft before the route changes.
  if (!draft) return null;

  return (
    <section ref={section} aria-label="Edit historical activity">
      <ActivityEditor input={draft.fields.input} change={journal.change}
        close={async () => { if (await journal.flush()) cancel(); }}
        discard={cancel} busy={saving} saving={saving} dirty={dirty} isNew={false} error={draft.error}
        conflict={draft.conflict} resolveConflict={journal.resolveConflict}>
        <fieldset className="border-t border-rule pt-2">
          <legend className="text-sm font-semibold">Activity tags</legend>
          <TagChoices tags={tags} selected={draft.fields.tags} toggle={journal.toggleTag} />
        </fieldset>
      </ActivityEditor>
    </section>
  );
}
