import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Button } from "../components/controls";

type EditGuard = {
  isDirty: () => boolean;
  flush: () => Promise<boolean>;
  discard: () => Promise<boolean>;
};

type Decision = "save" | "discard" | "cancel";
type Request = { finish: (decision: Decision) => void };

const LeaveContext = createContext<{
  register: (guard: EditGuard) => () => void;
  confirm: (guard: EditGuard) => Promise<boolean>;
  prompting: boolean;
} | null>(null);

export function useActivityLeave() {
  return useContext(LeaveContext)!;
}

export function useActivityGuard(active: boolean, guard: EditGuard) {
  const { register } = useActivityLeave();
  const { isDirty, flush, discard } = guard;
  useLayoutEffect(() => {
    if (active) return register({ isDirty, flush, discard });
  }, [active, register, isDirty, flush, discard]);
}

export function useActivityLeaveController() {
  const current = useRef<EditGuard | null>(null);
  const pending = useRef(false);
  const [request, setRequest] = useState<Request>();
  const [error, setError] = useState<string>();
  const register = useCallback((guard: EditGuard) => {
    current.current = guard;
    return () => { if (current.current === guard) current.current = null; };
  }, []);

  const confirm = useCallback(async (guard: EditGuard) => {
    if (pending.current) return false;
    if (!guard.isDirty()) return true;
    pending.current = true;
    try {
      const decision = await new Promise<Decision>((finish) => setRequest({ finish }));
      if (decision === "cancel") return false;
      if (decision === "save" && !await guard.flush()) return false;
      return await guard.discard();
    } finally {
      pending.current = false;
      setRequest(undefined);
    }
  }, []);

  const canLeave = useCallback(() => current.current ? confirm(current.current) : Promise.resolve(true), [confirm]);
  const hasDirtyEdit = useCallback(() => pending.current || Boolean(current.current?.isDirty()), []);
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void getCurrentWindow().listen<number>("notehelena://flush-journal", async ({ payload }) => {
      const saved = await canLeave();
      try {
        await invoke("finish_journal_close", { saved, request: payload });
      } catch {
        setError("The window could not close. Try closing it again.");
      }
    }).then(async (stop) => {
      if (disposed) { stop(); return; }
      unlisten = stop;
      await invoke("enable_journal_close");
    }).catch(() => setError("Could not enable protection for unsaved activity edits."));
    return () => { disposed = true; unlisten?.(); };
  }, [canLeave]);

  return { context: { register, confirm, prompting: Boolean(request) }, canLeave, hasDirtyEdit, request, error };
}

export const ActivityLeaveProvider = LeaveContext.Provider;

export function UnsavedActivityDialog({ request }: { request: Request }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const [decided, setDecided] = useState(false);

  useEffect(() => {
    const node = dialog.current;
    node?.showModal();
    cancel.current?.focus();
    return () => node?.close();
  }, []);

  function choose(decision: Decision) {
    if (decided) return;
    setDecided(true);
    request.finish(decision);
  }

  return (
    <dialog ref={dialog} aria-labelledby="unsaved-activity-title" className="backup-confirmation paper-panel"
      onCancel={(event) => { event.preventDefault(); choose("cancel"); }}>
      <h2 id="unsaved-activity-title" className="section-title">Unsaved activity changes</h2>
      <p className="my-4 text-sm text-muted">Save your edits before leaving, discard them, or return to editing.</p>
      <div className="flex flex-wrap gap-2">
        <Button variant="primary" disabled={decided} onClick={() => choose("save")}>Save</Button>
        <Button variant="danger" disabled={decided} onClick={() => choose("discard")}>Discard</Button>
        <Button ref={cancel} disabled={decided} onClick={() => choose("cancel")}>Cancel</Button>
      </div>
    </dialog>
  );
}
