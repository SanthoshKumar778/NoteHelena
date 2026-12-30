CREATE TABLE goals_next (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 160),
    description TEXT NOT NULL CHECK (length(description) <= 2000),
    category TEXT NOT NULL CHECK (length(category) <= 80),
    status TEXT NOT NULL CHECK (status IN ('not_started', 'in_progress', 'completed', 'archived')),
    progress INTEGER NOT NULL CHECK (progress BETWEEN 0 AND 100),
    start_date TEXT NOT NULL,
    target_date TEXT CHECK (target_date IS NULL OR target_date >= start_date),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL CHECK (updated_at >= created_at),
    CHECK (status = 'archived' OR (status = 'completed' AND progress = 100)
        OR (status = 'not_started' AND progress = 0) OR (status = 'in_progress' AND progress < 100))
) STRICT;

INSERT INTO goals_next
SELECT g.id, g.title, g.description, '',
       CASE WHEN g.status = 'completed' THEN 'completed' ELSE 'in_progress' END,
       CASE WHEN g.status = 'completed' THEN 100 ELSE min(99, coalesce(
           CAST(100 * sum(m.completed_at IS NOT NULL) / nullif(count(m.id), 0) AS INTEGER), 0)) END,
       min(coalesce(date(g.created_at / 1000.0, 'unixepoch'), '1970-01-01'), coalesce(g.target_date, '9999-12-31')),
       g.target_date, g.created_at, g.updated_at
FROM goals g LEFT JOIN goal_milestones m ON m.goal_id = g.id GROUP BY g.id;

CREATE TABLE goal_milestones_next (
    id TEXT PRIMARY KEY NOT NULL,
    goal_id TEXT NOT NULL REFERENCES goals_next(id) ON DELETE CASCADE,
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 160),
    position INTEGER NOT NULL CHECK (position >= 0),
    completed_at INTEGER,
    UNIQUE (goal_id, position)
) STRICT;
INSERT INTO goal_milestones_next SELECT * FROM goal_milestones;

CREATE TABLE goal_achievements (
    id INTEGER PRIMARY KEY,
    goal_id TEXT NOT NULL REFERENCES goals_next(id) ON DELETE CASCADE,
    occurred_at INTEGER NOT NULL
) STRICT;
INSERT INTO goal_achievements (goal_id, occurred_at)
SELECT g.id, coalesce(max(m.completed_at), g.updated_at)
FROM goals g LEFT JOIN goal_milestones m ON m.goal_id = g.id
WHERE g.status = 'completed' GROUP BY g.id;

DROP TABLE goal_milestones;
DROP TABLE goals;
ALTER TABLE goals_next RENAME TO goals;
ALTER TABLE goal_milestones_next RENAME TO goal_milestones;
CREATE INDEX goals_status_updated ON goals(status, updated_at DESC, id);
CREATE INDEX goal_achievements_goal ON goal_achievements(goal_id, occurred_at DESC);

CREATE TABLE habits (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 160),
    description TEXT NOT NULL CHECK (length(description) <= 2000),
    category TEXT NOT NULL CHECK (length(category) <= 80),
    start_date TEXT NOT NULL
) STRICT;

CREATE TABLE habit_schedule_revisions (
    habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
    effective_date TEXT NOT NULL,
    frequency TEXT NOT NULL CHECK (frequency IN ('daily', 'weekly', 'selected')),
    day_mask INTEGER NOT NULL CHECK (day_mask BETWEEN 1 AND 127),
    paused INTEGER NOT NULL CHECK (paused IN (0, 1)),
    PRIMARY KEY (habit_id, effective_date),
    CHECK ((frequency <> 'daily' OR day_mask = 127)
       AND (frequency <> 'weekly' OR (day_mask & (day_mask - 1)) = 0))
) STRICT;

CREATE TABLE habit_completions (
    habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
    local_date TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('completed', 'missed')),
    PRIMARY KEY (habit_id, local_date)
) STRICT;
