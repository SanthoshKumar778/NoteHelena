import { useCallback, useEffect, useRef, useState } from "react";
import { saveActivity, type Activity, type ActivityInput } from "../../lib/journal";

type Draft = {
  input: ActivityInput;
  committed: ActivityInput;
  isNew: boolean;
  error?: string;
};

function zone() {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

export function useActivityDraft(onCommit: (activity: Activity) => void) {
  const [draft, setDraft] = useState<Draft | null>(null);
  const [saving, setSaving] = useState(false);
  const latest = useRef<Draft | null>(null);
  const inFlight = useRef<Promise<boolean> | null>(null);

  const set = useCallback((value: Draft | null) => {
    latest.current = value;
    setDraft(value);
  }, []);

  const save = useCallback(() => {
    if (inFlight.current) return inFlight.current;
    const current = latest.current;
    if (!current || current.input === current.committed) return Promise.resolve(true);
    const { input, isNew } = current;
    if (!input.title.trim()) {
      set({ ...current, error: "Enter a title before saving." });
      return Promise.resolve(false);
    }

    setSaving(true);
    set({ ...current, error: undefined });
    const pending = saveActivity(input, isNew).then(
      (activity) => {
        const next = latest.current;
        if (next?.input.id === input.id) {
          set({ ...next, committed: input, isNew: false });
        }
        onCommit(activity);
        return true;
      },
      (error: Error) => {
        const next = latest.current;
        if (next?.input.id === input.id) set({ ...next, error: error.message });
        return false;
      },
    ).finally(() => {
      inFlight.current = null;
      setSaving(false);
    });
    inFlight.current = pending;
    return pending;
  }, [onCommit, set]);

  const flush = useCallback(async () => {
    while (latest.current && latest.current.input !== latest.current.committed) {
      if (!await save()) return false;
    }
    return true;
  }, [save]);

  const dirty = draft !== null && draft.input !== draft.committed;

  useEffect(() => {
    if (!dirty || draft?.error || saving) return;
    const timer = window.setTimeout(() => { void save(); }, 550);
    return () => window.clearTimeout(timer);
  }, [draft, dirty, save, saving]);

  const begin = useCallback((date: string, existing?: Activity) => {
    const input: ActivityInput = existing ? {
      id: existing.id, title: existing.title, description: existing.description, date: existing.date,
      category: existing.category, startTime: existing.startTime, endTime: existing.endTime,
      timeZone: existing.timeZone ?? zone(), completed: existing.completed,
    } : {
      id: crypto.randomUUID(), title: "", description: "", category: "", date,
      startTime: "", endTime: "", timeZone: zone(), completed: false,
    };
    set({ input, committed: input, isNew: !existing });
  }, [set]);

  function change(patch: Partial<ActivityInput>) {
    if (latest.current) set({
      ...latest.current,
      input: { ...latest.current.input, ...patch },
      error: undefined,
    });
  }

  function discard() {
    if (!inFlight.current) set(null);
  }

  return { draft, dirty, saving, begin, change, flush, discard };
}
