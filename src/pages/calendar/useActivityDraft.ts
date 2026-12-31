import { useCallback, useEffect, useRef, useState } from "react";
import { ActivityConflictError, saveActivity, type Activity, type ActivityConflict, type ActivityInput } from "../../lib/journal";
import { saveHistoryActivity, type HistoricalActivity } from "../../lib/history";

import { useActivityLeave } from "../../lib/activityLeave";

type Fields = { input: ActivityInput; tags: string[] };
type Draft = {
  fields: Fields;
  committed: Fields;
  revision: number | null;
  error?: string;
  conflict?: ActivityConflict;
};

function zone() {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

function activityInput(activity: Activity): ActivityInput {
  const { createdAt: _created, updatedAt: _updated, ...input } = activity;
  return { ...input, timeZone: input.timeZone ?? zone() };
}

const scheduleFields = ["date", "startTime", "endTime", "timeZone"] as const;

function mergeDraft(base: Fields, mine: Fields, latest: Fields): Fields {
  const input = { ...latest.input };
  function copyChanged<K extends keyof ActivityInput>(key: K) {
    if (mine.input[key] !== base.input[key]) input[key] = mine.input[key];
  }
  for (const key of ["title", "description", "category", "completed"] as const) copyChanged(key);
  if (scheduleFields.some((key) => mine.input[key] !== base.input[key])) {
    Object.assign(input, {
      date: mine.input.date, startTime: mine.input.startTime,
      endTime: mine.input.endTime, timeZone: mine.input.timeZone,
    });
  }
  const tags = latest.tags.filter((id) => !base.tags.includes(id) || mine.tags.includes(id));
  return { input, tags: [...new Set([...tags, ...mine.tags.filter((id) => !base.tags.includes(id))])] };
}

function startDraft(date: string, existing?: Activity, tags: string[] = []): Draft {
  const input = existing ? activityInput(existing) : {
    id: crypto.randomUUID(), title: "", description: "", category: "", date,
    startTime: "", endTime: "", timeZone: zone(), completed: false,
  };
  const fields = { input, tags };
  return { fields, committed: fields, revision: existing?.updatedAt ?? null };
}

export function useActivityDraft(onCommit: (activity: Activity) => void, mode: "calendar" | "history" = "calendar", initial?: HistoricalActivity) {
  const { prompting } = useActivityLeave();
  const [draft, setDraft] = useState<Draft | null>(() => initial
    ? startDraft(initial.activity.date, initial.activity, initial.tags.map((tag) => tag.id)) : null);
  const [saving, setSaving] = useState(false);
  const latest = useRef(draft);
  const inFlight = useRef<Promise<boolean> | null>(null);

  const set = useCallback((value: Draft | null) => {
    latest.current = value;
    setDraft(value);
  }, []);

  const save = useCallback(() => {
    if (inFlight.current) return inFlight.current;
    const current = latest.current;
    if (!current || current.fields === current.committed) return Promise.resolve(true);
    if (current.conflict) return Promise.resolve(false);
    const { fields, revision } = current;
    if (!fields.input.title.trim()) {
      set({ ...current, error: "Enter a title before saving." });
      return Promise.resolve(false);
    }

    setSaving(true);
    set({ ...current, error: undefined });
    const write = mode === "history" && revision !== null
      ? saveHistoryActivity(fields.input, fields.tags, revision)
      : saveActivity(fields.input, revision);
    const pending = write.then(
      (activity) => {
        const next = latest.current;
        if (next?.fields.input.id === fields.input.id) {
          const committed = { input: activityInput(activity), tags: fields.tags };
          set({ ...next, fields: next.fields === fields ? committed : next.fields,
            committed, revision: activity.updatedAt });
        }
        onCommit(activity);
        return true;
      },
      (error: Error) => {
        const next = latest.current;
        if (next?.fields.input.id === fields.input.id) {
          set({ ...next, error: error.message, conflict: error instanceof ActivityConflictError ? error.current : undefined });
        }
        return false;
      },
    ).finally(() => {
      inFlight.current = null;
      setSaving(false);
    });
    inFlight.current = pending;
    return pending;
  }, [mode, onCommit, set]);

  const flush = useCallback(async () => {
    while (latest.current && latest.current.fields !== latest.current.committed) {
      if (!await save()) return false;
    }
    return true;
  }, [save]);

  const isDirty = useCallback(() => Boolean(latest.current && latest.current.fields !== latest.current.committed), []);
  const dirty = isDirty();

  useEffect(() => {
    if (prompting || mode !== "calendar" || !dirty || draft?.error || saving) return;
    const timer = window.setTimeout(() => { void save(); }, 550);
    return () => window.clearTimeout(timer);
  }, [draft, dirty, mode, prompting, save, saving]);

  const begin = useCallback((date: string, existing?: Activity) => {
    set(startDraft(date, existing));
  }, [set]);

  function change(patch: Partial<ActivityInput>) {
    const current = latest.current;
    if (current) set({ ...current, fields: { ...current.fields, input: { ...current.fields.input, ...patch } },
      error: current.conflict ? current.error : undefined });
  }

  function toggleTag(id: string) {
    const current = latest.current;
    if (!current) return;
    const { tags } = current.fields;
    set({ ...current, fields: { ...current.fields, tags: tags.includes(id) ? tags.filter((tag) => tag !== id) : [...tags, id] },
      error: current.conflict ? current.error : undefined });
  }

  function resolveConflict(action: "reload" | "merge") {
    const current = latest.current;
    if (!current?.conflict) return;
    const { activity, tagIds } = current.conflict;
    const committed = { input: activityInput(activity), tags: tagIds ?? current.committed.tags };
    set({ committed, revision: activity.updatedAt,
      fields: action === "reload" ? committed : mergeDraft(current.committed, current.fields, committed) });
    if (action === "reload") onCommit(activity);
    else void flush();
  }

  const discard = useCallback(() => {
    if (inFlight.current) return false;
    set(null);
    return true;
  }, [set]);

  const discardAfterWrite = useCallback(async () => {
    await inFlight.current;
    return discard();
  }, [discard]);

  return { draft, dirty, isDirty, saving, begin, change, toggleTag, resolveConflict, flush, discard, discardAfterWrite };
}
