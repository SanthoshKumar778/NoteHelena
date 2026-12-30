import type { Goal } from "../lib/productivity";
import { formatDate } from "../pages/calendar/dates";
import { Badge } from "./surfaces";

export function GoalProgress({ goal }: { goal: Goal }) {
  const total = goal.milestones.length;
  const completed = goal.milestones.filter((milestone) => milestone.completed).length;
  return (
    <div className="min-w-0 space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="min-w-0 font-semibold wrap-anywhere">{goal.title}</h3>
        <Badge>{goal.completed ? "Completed" : "Active"}</Badge>
      </div>
      {goal.targetDate && <p className="text-xs text-muted">Due <time dateTime={goal.targetDate}>{formatDate(goal.targetDate)}</time></p>}
      {total > 0 && (
        <>
          <progress aria-label={`${goal.title} milestone completion`} className="progress-meter block" max={total} value={completed} />
          <p className="text-xs text-muted">{completed} of {total} milestones</p>
        </>
      )}
    </div>
  );
}
