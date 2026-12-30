import { useEffect, useRef, useState } from "react";
import { saveHistoryActivity, type HistoricalActivity, type Tag } from "../../lib/history";
import type { ActivityInput } from "../../lib/journal";
import { useMutation } from "../../lib/useMutation";
import { ActivityEditor } from "../calendar/ActivityEditor";
import { TagChoices } from "./HistoryFilters";

export function HistoryEditor({ record, tags, cancel, saved }: {
  record: HistoricalActivity; tags: Tag[]; cancel: () => void; saved: () => void;
}) {
  const [input, setInput] = useState<ActivityInput>(() => ({
    ...record.activity, timeZone: record.activity.timeZone ?? (Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC"),
  }));
  const [selected, setSelected] = useState(() => record.tags.map((tag) => tag.id));
  const [dirty, setDirty] = useState(false);
  const section = useRef<HTMLElement>(null);
  const { busy, error, run } = useMutation(saved);
  useEffect(() => { section.current?.scrollIntoView({ block: "nearest" }); }, []);

  function save() {
    if (!dirty) { cancel(); return; }
    void run(() => saveHistoryActivity(input, selected, record.activity.updatedAt));
  }

  return (
    <section ref={section} aria-label="Edit historical activity">
      <ActivityEditor input={input} change={(patch) => {
        setInput((current) => ({ ...current, ...patch })); setDirty(true);
      }} close={save} discard={cancel} busy={busy} saving={busy} dirty={dirty} isNew={false} error={error}>
        <fieldset className="border-t border-rule pt-2">
          <legend className="text-sm font-semibold">Activity tags</legend>
          <TagChoices tags={tags} selected={selected} toggle={(id) => {
            setSelected((current) => current.includes(id) ? current.filter((value) => value !== id) : [...current, id]);
            setDirty(true);
          }} />
        </fieldset>
      </ActivityEditor>
    </section>
  );
}
