import { isTauri } from "@tauri-apps/api/core";
import { Plus, Target } from "lucide-react";
import { useCallback, useState } from "react";
import { Button } from "../../components/controls";
import { GoalForm } from "../../components/GoalForm";
import { GoalProgress } from "../../components/GoalProgress";
import { ProductivityContent } from "../../components/ProductivityContent";
import { EmptyState, Panel } from "../../components/surfaces";
import { deleteGoal, goalAchievements, listGoals, setGoalProgress, useProductivityQuery, type Goal } from "../../lib/productivity";
import { useMutation } from "../../lib/useMutation";

function Achievements({ id, revision }: { id: string; revision: number }) {
  const load = useCallback(() => goalAchievements(id), [id]);
  const query = useProductivityQuery(load, true, revision);
  return (
    <ProductivityContent {...query}>
      {(events) => events.length ? <ol className="list-disc space-y-1 pl-5 text-sm">
        {events.map((event, index) => <li key={index}>{new Date(event).toLocaleString()}</li>)}
      </ol> : <p className="text-sm text-muted">No completions recorded.</p>}
    </ProductivityContent>
  );
}

export function GoalManagement({ revision, onChange }: { revision: number; onChange: () => void }) {
  const query = useProductivityQuery(listGoals, true, revision);
  const visible = query.result.status === "loading" && query.latest ?
    { status: "ready" as const, data: query.latest } : query.result;
  const { busy, error, run } = useMutation(onChange);
  const updating = busy || query.result.status === "loading";
  const [creating, setCreating] = useState(false);
  const [editing, setEditing] = useState<Goal>();
  const [confirm, setConfirm] = useState<string>();
  const [history, setHistory] = useState<string>();

  function closeForm() { setCreating(false); setEditing(undefined); }

  return (
    <Panel aria-labelledby="goal-list" className="space-y-4 p-[clamp(1rem,3.2vw,2.25rem)]">
      <div className="section-rule">
        <h2 id="goal-list" className="section-title">Goals</h2>
        <Button variant="primary" disabled={!isTauri() || creating || !!editing} onClick={() => setCreating(true)}>
          <Plus aria-hidden="true" size={16} /> Create goal
        </Button>
      </div>
      {(creating || editing) && <GoalForm key={editing?.id ?? "new"} goal={editing} onCancel={closeForm} onSaved={() => { closeForm(); onChange(); }} />}
      {error && <p role="alert" className="inline-alert">{error}</p>}
      <ProductivityContent result={visible} retry={query.retry}>
        {(goals) => goals.length === 0 ? (
          <EmptyState icon={Target} title="No goals to track" description="Create a goal to start tracking progress." />
        ) : (
          <ul className="divide-y divide-rule">
            {goals.map((goal) => (
              <li key={goal.id} className="space-y-3 py-4 first:pt-0 last:pb-0">
                <GoalProgress goal={goal} />
                {goal.description && <p className="whitespace-pre-wrap text-sm text-muted wrap-anywhere">{goal.description}</p>}
                {goal.milestones.length > 0 && <ul className="space-y-2">
                  {goal.milestones.map((milestone) => <li key={milestone.id}>
                    <label className="flex items-start gap-2 text-sm wrap-anywhere">
                      <input type="checkbox" className="mt-0.5 size-4 shrink-0" disabled={updating || goal.status === "archived"} checked={milestone.completed}
                        onChange={(event) => { void run(() => setGoalProgress(goal.id, milestone.id, event.target.checked)); }} />
                      {milestone.label}
                    </label>
                  </li>)}
                </ul>}
                <div className="flex flex-wrap gap-2">
                  {goal.milestones.length === 0 && goal.status !== "archived" && (
                    <Button disabled={updating} onClick={() => { void run(() => setGoalProgress(goal.id, null, !goal.completed)); }}>
                      {goal.completed ? "Reopen goal" : "Complete goal"}
                    </Button>
                  )}
                  <Button disabled={updating} onClick={() => { setCreating(false); setEditing(goal); }}>Edit goal</Button>
                  <Button variant="ghost" aria-expanded={history === goal.id} onClick={() => setHistory(history === goal.id ? undefined : goal.id)}>Completion history</Button>
                  <Button variant="ghost" disabled={updating} onClick={() => setConfirm(goal.id)}>Delete goal</Button>
                </div>
                {history === goal.id && <Achievements id={goal.id} revision={revision} />}
                {confirm === goal.id && <div className="inline-alert flex flex-wrap items-center gap-2" role="group" aria-label="Confirm goal deletion">
                  <p className="grow">Delete this goal and its milestones? Recorded goal completions stay in Analytics. To keep the goal and its history view, set its status to Archived.</p>
                  <Button variant="danger" disabled={updating} onClick={async () => { if (await run(() => deleteGoal(goal.id))) { setConfirm(undefined); if (editing?.id === goal.id) closeForm(); } }}>Confirm delete goal</Button>
                  <Button disabled={updating} onClick={() => setConfirm(undefined)}>Cancel</Button>
                </div>}
              </li>
            ))}
          </ul>
        )}
      </ProductivityContent>
    </Panel>
  );
}
