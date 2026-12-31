import { useState, type FormEvent } from "react";
import { Button } from "../../components/controls";
import { saveHabit, weekdays, type Frequency, type Habit } from "../../lib/habits";
import { useMutation } from "../../lib/useMutation";

export function HabitForm({ habit, today, onSaved, onCancel }: { habit?: Habit; today: string; onSaved: () => void; onCancel: () => void }) {
  const [id] = useState(() => habit?.id ?? crypto.randomUUID());
  const [frequency, setFrequency] = useState<Frequency>(habit?.frequency ?? "daily");
  const { busy, error, run } = useMutation(onSaved);

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    void run(() => saveHabit({
      id, name: String(form.get("name")), description: String(form.get("description")),
      category: String(form.get("category")), startDate: habit?.startDate ?? String(form.get("startDate")),
      frequency, days: form.getAll("days").map(Number),
    }, today, !habit));
  }

  return (
    <form aria-label={habit ? "Edit habit" : "Create a habit"} onSubmit={submit} className="soft-inset space-y-3 p-4">
      <h3 className="section-title">{habit ? "Edit habit" : "Create a habit"}</h3>
      {error && <p role="alert" className="inline-alert">{error}</p>}
      <fieldset disabled={busy} className="space-y-3 text-sm">
        <label className="grid gap-1.5">Habit name<input autoFocus name="name" required className="entry-field" maxLength={160} defaultValue={habit?.name} /></label>
        <label className="grid gap-1.5">Description<textarea name="description" rows={2} className="entry-field" maxLength={2000} defaultValue={habit?.description} /></label>
        <div className="journal-form-grid">
          <label className="grid gap-1.5">Category<input name="category" className="entry-field" maxLength={80} defaultValue={habit?.category} /></label>
          {!habit && <label className="grid gap-1.5">Start date<input type="date" name="startDate" required max={today} defaultValue={today} className="entry-field" /></label>}
          <label className="grid gap-1.5">Frequency<select className="entry-field" value={frequency} onChange={(event) => setFrequency(event.target.value as Frequency)}>
            <option value="daily">Daily</option><option value="weekly">Weekly</option><option value="selected">Selected days</option>
          </select></label>
        </div>
        {frequency !== "daily" && <fieldset key={frequency} className="flex flex-wrap gap-x-3 gap-y-2">
          <legend className="mb-1 font-medium">{frequency === "weekly" ? "Choose a weekday" : "Choose scheduled days"}</legend>
          {weekdays.map((day, index) => <label key={day} className="flex items-center gap-1.5">
            <input type={frequency === "weekly" ? "radio" : "checkbox"} name="days" value={index}
              required={frequency === "weekly"} defaultChecked={habit?.frequency === frequency && habit.days.includes(index)} /> {day}
          </label>)}
        </fieldset>}
        {habit && <p className="text-xs text-muted">Schedule changes start tomorrow. Today and earlier dates keep their schedules.</p>}
      </fieldset>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" variant="primary" disabled={busy}>{busy ? "Saving…" : "Save habit"}</Button>
        <Button disabled={busy} onClick={onCancel}>Cancel</Button>
      </div>
    </form>
  );
}
