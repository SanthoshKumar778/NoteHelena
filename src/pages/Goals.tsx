import { isTauri } from "@tauri-apps/api/core";
import { Plus, Repeat, Target } from "lucide-react";
import { useRef, useState } from "react";
import { Button } from "../components/controls";
import { GoalForm } from "../components/GoalForm";
import { GoalProgress } from "../components/GoalProgress";
import { ProductivityContent } from "../components/ProductivityContent";
import { EmptyState, PageIntro, Panel } from "../components/surfaces";
import { listGoals, setGoalProgress, useProductivityQuery } from "../lib/productivity";

export function Goals({ revision, onChange }: { revision: number; onChange: () => void }) {
  const query = useProductivityQuery(listGoals, true, revision);
  const [creating, setCreating] = useState(false);
  const busy = useRef(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string>();

  async function update(goalId: string, milestoneId: string | null, completed: boolean) {
    if (busy.current) return;
    busy.current = true;
    setSaving(true);
    setError(undefined);
    try {
      await setGoalProgress(goalId, milestoneId, completed);
      onChange();
    } catch (error) {
      setError(error instanceof Error ? error.message : "Could not update this goal. Try again.");
    } finally {
      busy.current = false;
      setSaving(false);
    }
  }

  return (
    <>
      <PageIntro>Goals <em>&amp; habits</em></PageIntro>
      <div className="editorial-columns">
        <Panel aria-labelledby="goal-list" className="space-y-4 p-[clamp(1rem,3.2vw,2.25rem)]">
          <div className="section-rule">
            <h2 id="goal-list" className="section-title">Goals</h2>
            <Button variant="primary" disabled={!isTauri() || creating} onClick={() => setCreating(true)}>
              <Plus aria-hidden="true" size={16} /> Create goal
            </Button>
          </div>
          {creating && <GoalForm onCancel={() => setCreating(false)} onSaved={() => { setCreating(false); onChange(); }} />}
          {error && <p role="alert" className="inline-alert">{error}</p>}
          <ProductivityContent {...query}>
            {(goals) => goals.length === 0 ? (
              <EmptyState icon={Target} title="No goals to track" description="Create a goal to start tracking progress." />
            ) : (
              <ul className="divide-y divide-rule">
                {goals.map((goal) => (
                  <li key={goal.id} className="space-y-3 py-4 first:pt-0 last:pb-0">
                    <GoalProgress goal={goal} />
                    {goal.description && <p className="whitespace-pre-wrap text-sm text-muted wrap-anywhere">{goal.description}</p>}
                    {goal.milestones.length ? (
                      <ul className="space-y-2">
                        {goal.milestones.map((milestone) => (
                          <li key={milestone.id}>
                            <label className="flex items-start gap-2 text-sm wrap-anywhere">
                              <input type="checkbox" className="mt-0.5 size-4 shrink-0" disabled={saving} checked={milestone.completed}
                                onChange={(event) => { void update(goal.id, milestone.id, event.target.checked); }} />
                              {milestone.label}
                            </label>
                          </li>
                        ))}
                      </ul>
                    ) : (
                      <Button disabled={saving} onClick={() => { void update(goal.id, null, !goal.completed); }}>
                        {goal.completed ? "Reopen goal" : "Complete goal"}
                      </Button>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </ProductivityContent>
        </Panel>
        <section aria-labelledby="habit-list">
          <div className="section-rule">
            <h2 id="habit-list" className="section-title">Habits</h2>
          </div>
          <EmptyState className="mt-3" icon={Repeat} title="No habits to track" description="Habit schedules and check-ins will appear here." />
        </section>
      </div>
    </>
  );
}
