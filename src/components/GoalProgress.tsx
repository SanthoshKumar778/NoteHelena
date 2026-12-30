import { goalStatuses, type Goal } from "../lib/productivity";
import { formatDate } from "../pages/calendar/dates";
import { Badge } from "./surfaces";

export function GoalProgress({ goal }: { goal: Goal }) {
  const total = goal.milestones.length;
  const completed = goal.milestones.filter((milestone) => milestone.completed).length;
  return (
    <div className="min-w-0 space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="min-w-0 font-semibold wrap-anywhere">{goal.title}</h3>
        <div className="flex flex-wrap gap-1">
          <Badge>{goalStatuses[goal.status]}</Badge>
          {goal.timing && <Badge className={goal.timing === "overdue" ? "text-error" : ""}>{goal.timing === "overdue" ? "Overdue" : "Upcoming"}</Badge>}
        </div>
      </div>
      <p className="text-xs text-muted">
        {goal.category && <>{goal.category} · </>}
        Starts <time dateTime={goal.startDate}>{formatDate(goal.startDate)}</time>
        {goal.targetDate && <> · Due <time dateTime={goal.targetDate}>{formatDate(goal.targetDate)}</time></>}
      </p>
      <progress aria-label={`${goal.title} progress`} className="progress-meter block" max={100} value={goal.progress} />
      <p className="text-xs text-muted">{goal.progress}% complete{total > 0 && ` · ${completed} of ${total} milestones`}</p>
    </div>
  );
}
