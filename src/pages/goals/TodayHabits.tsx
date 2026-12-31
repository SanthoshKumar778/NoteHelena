import { ArrowRight, Repeat } from "lucide-react";
import { useCallback } from "react";
import { Button } from "../../components/controls";
import { ProductivityContent } from "../../components/ProductivityContent";
import { Badge, EmptyState } from "../../components/surfaces";
import { todayHabits, setHabitLog } from "../../lib/habits";
import { useProductivityQuery } from "../../lib/productivity";
import { useMutation } from "../../lib/useMutation";

export function TodayHabits({ today, revision, onChange }: { today: string; revision: number; onChange: () => void }) {
  const load = useCallback(() => todayHabits(today), [today]);
  const query = useProductivityQuery(load, true, revision);
  const { busy, error, run } = useMutation(onChange);
  return (
    <section aria-labelledby="dashboard-habits" className="space-y-3">
      <div className="section-rule">
        <h2 id="dashboard-habits" className="section-title">Today’s habits</h2>
        <a href="#goals" className="ui-text-link">Manage habits <ArrowRight aria-hidden="true" size={14} /></a>
      </div>
      {error && <p role="alert" className="inline-alert">{error}</p>}
      <ProductivityContent {...query}>
        {(habits) => {
          const complete = habits.filter((habit) => habit.todayStatus === "completed").length;
          return habits.length === 0 ? <EmptyState icon={Repeat} title="No habits scheduled today" /> : <>
            <p className="text-sm text-muted">{complete} of {habits.length} habits completed</p>
            <ul className="divide-y divide-rule">
              {habits.map((habit) => <li key={habit.id} className="flex flex-wrap items-center justify-between gap-2 py-2">
                <span className="min-w-0 font-medium wrap-anywhere">{habit.name}</span>
                {habit.todayStatus === "completed" ? <Badge>Completed</Badge> :
                  <Button aria-label={`Complete ${habit.name}`} disabled={busy} onClick={() => { void run(() => setHabitLog(habit.id, today, today, "completed")); }}>Mark complete</Button>}
              </li>)}
            </ul>
          </>;
        }}
      </ProductivityContent>
    </section>
  );
}
