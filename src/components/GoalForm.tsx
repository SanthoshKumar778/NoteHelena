import { useState, type FormEvent } from "react";
import { createGoal, goalStatuses, updateGoal, type Goal, type GoalStatus } from "../lib/productivity";
import { useMutation } from "../lib/useMutation";
import { todayKey } from "../pages/calendar/dates";
import { Button } from "./controls";

export function GoalForm({ goal, onSaved, onCancel }: { goal?: Goal; onSaved: () => void; onCancel: () => void }) {
  const [id] = useState(() => goal?.id ?? crypto.randomUUID());
  const { busy, error, run } = useMutation(onSaved);
  const heading = goal ? "Edit goal" : "Create a goal";

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const data = {
      id, title: String(form.get("title")), category: String(form.get("category")),
      description: String(form.get("description")), targetDate: String(form.get("targetDate")) || null,
      startDate: String(form.get("startDate")),
    };
    void run(() => goal ? updateGoal({
      ...data, status: form.get("status") as GoalStatus, progress: Number(form.get("progress")),
    }) : createGoal({
      ...data, milestones: String(form.get("milestones")).split(/\r?\n/).map((label) => label.trim()).filter(Boolean),
    }));
  }

  return (
    <form onSubmit={submit} aria-label={heading} className="paper-panel space-y-3.5 p-4">
      <h3 className="section-title">{heading}</h3>
      {error && <p role="alert" className="inline-alert">{error}</p>}
      <fieldset disabled={busy} className="space-y-3 text-sm">
        <label className="grid gap-1.5">Goal title<input autoFocus name="title" required maxLength={160} defaultValue={goal?.title} className="entry-field" /></label>
        <label className="grid gap-1.5">Description<textarea name="description" rows={2} maxLength={2000} defaultValue={goal?.description} className="entry-field" /></label>
        <div className="journal-form-grid">
          <label className="grid gap-1.5">Category<input name="category" maxLength={80} defaultValue={goal?.category} className="entry-field" /></label>
          <label className="grid gap-1.5">Start date<input name="startDate" type="date" required defaultValue={goal?.startDate ?? todayKey()} className="entry-field" /></label>
          <label className="grid gap-1.5">Target date<input name="targetDate" type="date" defaultValue={goal?.targetDate ?? ""} className="entry-field" /></label>
        </div>
        {goal ? (
          <div className="journal-form-grid">
            <label className="grid gap-1.5">Status
              <select name="status" defaultValue={goal.status} className="entry-field">
                {Object.entries(goalStatuses).map(([status, label]) => <option key={status} value={status}>{label}</option>)}
              </select>
            </label>
            <label className="grid gap-1.5">Progress (%)<input type="number" name="progress" required min={0} max={100} defaultValue={goal.progress} className="entry-field" /></label>
            <p className="text-xs text-muted">Not Started sets progress to 0%. Completed sets it to 100%.</p>
          </div>
        ) : (
          <label className="grid gap-1.5">Milestones (one per line)<textarea name="milestones" rows={3} maxLength={3220} className="entry-field" /></label>
        )}
      </fieldset>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" variant="primary" disabled={busy}>{busy ? "Saving…" : "Save goal"}</Button>
        <Button disabled={busy} onClick={onCancel}>Cancel</Button>
      </div>
    </form>
  );
}
