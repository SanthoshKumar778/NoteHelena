-- An achievement belongs to a historical goal identity, even after the goal is deleted.
CREATE TABLE retained_goal_achievements (
    id INTEGER PRIMARY KEY,
    goal_id TEXT NOT NULL,
    occurred_at INTEGER NOT NULL
) STRICT;
INSERT INTO retained_goal_achievements SELECT id, goal_id, occurred_at FROM goal_achievements;
DROP TABLE goal_achievements;
ALTER TABLE retained_goal_achievements RENAME TO goal_achievements;
CREATE INDEX goal_achievements_goal ON goal_achievements(goal_id, occurred_at DESC);
CREATE INDEX goal_achievements_period ON goal_achievements(occurred_at, goal_id);

-- Earlier versions could log a date and then change its schedule on that same day.
CREATE TABLE habit_log_exceptions (
    habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
    local_date TEXT NOT NULL,
    PRIMARY KEY (habit_id, local_date)
) STRICT;
INSERT INTO habit_log_exceptions
SELECT log.habit_id, log.local_date
FROM habit_completions log
LEFT JOIN habit_schedule_revisions revision ON revision.habit_id = log.habit_id
AND revision.effective_date = (
    SELECT max(effective_date) FROM habit_schedule_revisions
    WHERE habit_id = log.habit_id AND effective_date <= log.local_date
)
WHERE revision.habit_id IS NULL OR revision.paused
   OR (revision.day_mask & (1 << CAST(strftime('%w', log.local_date) AS INTEGER))) = 0;
