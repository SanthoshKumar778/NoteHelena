import { isTauri } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight, Plus, Repeat } from "lucide-react";
import { useCallback, useState } from "react";
import { Button } from "../../components/controls";
import { ProductivityContent } from "../../components/ProductivityContent";
import { Badge, EmptyState, Panel } from "../../components/surfaces";
import { deleteHabit, habitHistory, listHabits, pauseHabit, setHabitLog, weekdays, type Habit } from "../../lib/habits";
import { useProductivityQuery } from "../../lib/productivity";
import { useMutation } from "../../lib/useMutation";
import { calendarMonth, formatDate, shiftMonth } from "../calendar/dates";
import { HabitForm } from "./HabitForm";

function History({ habit, today, revision, onChange }: { habit: Habit; today: string; revision: number; onChange: () => void }) {
  const [monthDate, setMonthDate] = useState(today);
  const [selected, setSelected] = useState(today);
  const month = calendarMonth(monthDate);
  const load = useCallback(() => habitHistory(habit.id, month.start, today), [habit.id, month.start, today]);
  const query = useProductivityQuery(load, true, revision);
  const { busy, error, run } = useMutation(onChange);
  const previous = shiftMonth(month.start, -1);
  const next = shiftMonth(month.start, 1);

  function navigate(date: string) {
    setMonthDate(date);
    setSelected(date);
  }

  return (
    <section className="soft-inset space-y-3 p-3" aria-label={`${habit.name} history`}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h4 className="font-display text-2xl">{month.label}</h4>
        <div className="flex gap-1">
          <Button iconOnly aria-label="Previous habit month" disabled={!previous || month.start <= calendarMonth(habit.startDate).start}
            onClick={() => { if (previous) navigate(previous); }}><ChevronLeft size={16} aria-hidden="true" /></Button>
          <Button iconOnly aria-label="Next habit month" disabled={!next || next > today}
            onClick={() => { if (next) navigate(next); }}><ChevronRight size={16} aria-hidden="true" /></Button>
          <Button onClick={() => navigate(today)}>Today</Button>
        </div>
      </div>
      {error && <p role="alert" className="inline-alert">{error}</p>}
      <ProductivityContent {...query}>
        {(days) => {
          const day = days.find((day) => day.date === selected);
          const canLog = !!day && day.date <= today && (day.scheduled || day.legacyLogDate);
          return <>
            <div className="grid grid-cols-7 gap-1">
              {weekdays.map((day) => <span key={day} className="text-center text-xs text-muted">{day}</span>)}
              {Array.from({ length: month.leading }, (_, i) => <span key={i} />)}
              {days.map(({ date, status, scheduled, legacyLogDate }) => <button key={date} type="button"
                aria-label={`${formatDate(date)}, ${status ?? (scheduled ? "scheduled" : legacyLogDate ? "historical log date" : "not scheduled")}`}
                aria-current={date === today ? "date" : undefined} aria-pressed={date === selected}
                onClick={() => setSelected(date)} className="calendar-day min-h-10 text-xs">
                {Number(date.slice(-2))}
                {status ? <span aria-hidden="true">{status === "completed" ? "✓" : "×"}</span> :
                  scheduled ? <span aria-hidden="true">·</span> : null}
              </button>)}
            </div>
            <p className="text-xs text-muted">✓ Completed · × Missed · · Scheduled</p>
            {day && <div className="space-y-2 border-t border-rule pt-2">
              <p className="text-sm font-medium">{formatDate(selected)} · {day.status ?? (day.scheduled ? "Scheduled" : day.legacyLogDate ? "Historical log date" : "Not scheduled")}</p>
              {canLog && <div className="flex flex-wrap gap-1.5">
                <Button disabled={busy || day.status === "completed"} onClick={() => { void run(() => setHabitLog(habit.id, selected, today, "completed")); }}>Mark complete</Button>
                <Button disabled={busy || day.status === "missed"} onClick={() => { void run(() => setHabitLog(habit.id, selected, today, "missed")); }}>Mark missed</Button>
                {day.status && <Button disabled={busy} variant="ghost" onClick={() => { void run(() => setHabitLog(habit.id, selected, today, null)); }}>Clear log</Button>}
              </div>}
            </div>}
          </>;
        }}
      </ProductivityContent>
    </section>
  );
}

export function Habits({ today, revision, onChange }: { today: string; revision: number; onChange: () => void }) {
  const load = useCallback(() => listHabits(today), [today]);
  const query = useProductivityQuery(load, true, revision);
  const visible = query.result.status === "loading" && query.latest ?
    { status: "ready" as const, data: query.latest } : query.result;
  const { busy, error, run } = useMutation(onChange);
  const updating = busy || query.result.status === "loading";
  const [creating, setCreating] = useState(false);
  const [editing, setEditing] = useState<Habit>();
  const [confirm, setConfirm] = useState<string>();
  const [open, setOpen] = useState<string>();
  function closeForm() { setCreating(false); setEditing(undefined); }

  return (
    <Panel aria-labelledby="habit-list" className="space-y-4 p-[clamp(1rem,3.2vw,2.25rem)]">
      <div className="section-rule">
        <h2 id="habit-list" className="section-title">Habits</h2>
        <Button variant="primary" disabled={!isTauri() || creating || !!editing} onClick={() => setCreating(true)}>
          <Plus aria-hidden="true" size={16} /> Create habit
        </Button>
      </div>
      {(creating || editing) && <HabitForm key={editing?.id ?? "new"} habit={editing} today={today} onCancel={closeForm} onSaved={() => { closeForm(); onChange(); }} />}
      {error && <p role="alert" className="inline-alert">{error}</p>}
      <ProductivityContent result={visible} retry={query.retry}>
        {(habits) => habits.length === 0 ? <EmptyState icon={Repeat} title="No habits to track" description="Create a habit and choose the days you want to practice." /> :
          <ul className="divide-y divide-rule">
            {habits.map((habit) => (
              <li key={habit.id} className="space-y-3 py-4 first:pt-0 last:pb-0">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h3 className="font-semibold wrap-anywhere">{habit.name}</h3>
                  {habit.pausedToday && <Badge>Paused</Badge>}
                </div>
                <p className="text-xs text-muted">
                  {habit.category && <>{habit.category} · </>}
                  {habit.frequency === "daily" ? "Daily" : `${habit.frequency === "weekly" ? "Weekly" : "Selected days"} · ${habit.days.map((day) => weekdays[day]).join(", ")}`}
                </p>
                {habit.scheduleChangeDate && <p className="text-xs text-muted">
                  {habit.paused ? "Paused from" : "Schedule applies from"} {formatDate(habit.scheduleChangeDate)}
                </p>}
                {habit.description && <p className="whitespace-pre-wrap text-sm text-muted wrap-anywhere">{habit.description}</p>}
                <dl className="grid grid-cols-2 gap-2 border-y border-rule py-2 text-sm">
                  <div><dt className="text-muted">Current streak</dt><dd className="font-semibold">{habit.currentStreak}</dd></div>
                  <div><dt className="text-muted">Longest streak</dt><dd className="font-semibold">{habit.longestStreak}</dd></div>
                </dl>
                <div className="flex flex-wrap gap-2">
                  <Button disabled={updating} onClick={() => { setCreating(false); setEditing(habit); }}>Edit habit</Button>
                  <Button disabled={updating} onClick={() => { void run(() => pauseHabit(habit.id, today, !habit.paused)); }}>{habit.paused ? "Resume habit" : "Pause habit"}</Button>
                  <Button variant="ghost" aria-expanded={open === habit.id} onClick={() => setOpen(open === habit.id ? undefined : habit.id)}>Habit history</Button>
                  <Button variant="ghost" disabled={updating} onClick={() => setConfirm(habit.id)}>Delete habit</Button>
                </div>
                {confirm === habit.id && <div className="inline-alert flex flex-wrap items-center gap-2" role="group" aria-label="Confirm habit deletion">
                  <p className="grow">Permanently delete this habit and all its logs? Pause it to keep its history.</p>
                  <Button variant="danger" disabled={updating} onClick={async () => { if (await run(() => deleteHabit(habit.id))) { setConfirm(undefined); if (editing?.id === habit.id) closeForm(); } }}>Confirm delete habit</Button>
                  <Button disabled={updating} onClick={() => setConfirm(undefined)}>Cancel</Button>
                </div>}
                {open === habit.id && <History habit={habit} today={today} revision={revision} onChange={onChange} />}
              </li>
            ))}
          </ul>}
      </ProductivityContent>
    </Panel>
  );
}
