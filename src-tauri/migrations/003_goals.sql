CREATE TABLE goals (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 160),
    description TEXT NOT NULL CHECK (length(description) <= 2000),
    status TEXT NOT NULL CHECK (status IN ('active', 'completed')),
    target_date TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL CHECK (updated_at >= created_at)
) STRICT;

CREATE INDEX goals_status_updated ON goals(status, updated_at DESC, id);

CREATE TABLE goal_milestones (
    id TEXT PRIMARY KEY NOT NULL,
    goal_id TEXT NOT NULL REFERENCES goals(id) ON DELETE CASCADE,
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 160),
    position INTEGER NOT NULL CHECK (position >= 0),
    completed_at INTEGER,
    UNIQUE (goal_id, position)
) STRICT;

CREATE INDEX calendar_events_completion ON calendar_events(completed);
