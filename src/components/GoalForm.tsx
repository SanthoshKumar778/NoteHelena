import { useRef, useState, type FormEvent } from "react";
import { createGoal } from "../lib/productivity";
import { Button } from "./controls";

export function GoalForm({ onSaved, onCancel }: { onSaved: () => void; onCancel: () => void }) {
  const id = useRef<string | null>(null);
  const pending = useRef(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string>();

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (pending.current) return;

    const form = new FormData(event.currentTarget);
    id.current ??= crypto.randomUUID();
    pending.current = true;
    setSaving(true);
    setError(undefined);
    try {
      await createGoal({
        id: id.current,
        title: String(form.get("title")),
        description: String(form.get("description")),
        targetDate: String(form.get("targetDate")) || null,
        milestones: String(form.get("milestones")).split(/\r?\n/).map((label) => label.trim()).filter(Boolean),
      });
    } catch (error) {
      setError(error instanceof Error ? error.message : "Could not create the goal. Try again.");
      return;
    } finally {
      pending.current = false;
      setSaving(false);
    }
    onSaved();
  }

  return (
    <form onSubmit={submit} aria-label="Create a goal" className="paper-panel space-y-3.5 p-[clamp(1rem,2.5vw,1.75rem)]">
      <h2 className="section-title">Create a goal</h2>
      {error && <p role="alert" className="inline-alert">{error}</p>}
      <fieldset disabled={saving} className="space-y-3">
        <div className="journal-form-grid">
          <label className="grid min-w-0 gap-1.5 text-sm font-medium">
            Goal title
            <input autoFocus name="title" required maxLength={160} className="entry-field" />
          </label>
          <label className="grid min-w-0 gap-1.5 text-sm font-medium">
            Target date (optional)
            <input name="targetDate" type="date" min="0001-01-01" max="9999-12-31" className="entry-field" />
          </label>
        </div>
        <label className="grid gap-1.5 text-sm font-medium">
          Description (optional)
          <textarea name="description" rows={2} maxLength={2000} className="entry-field" />
        </label>
        <label className="grid gap-1.5 text-sm font-medium">
          Milestones (optional)
          <textarea name="milestones" aria-describedby="goal-milestones-help" rows={3} maxLength={3220} className="entry-field" />
        </label>
        <p id="goal-milestones-help" className="text-xs text-muted">Enter one milestone per line to track progress.</p>
      </fieldset>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" variant="primary" disabled={saving}>{saving ? "Creating…" : "Save goal"}</Button>
        <Button disabled={saving} onClick={onCancel}>Cancel</Button>
      </div>
    </form>
  );
}
