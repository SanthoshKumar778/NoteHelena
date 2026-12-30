CREATE TABLE calendar_events (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 160),
    description TEXT NOT NULL CHECK (length(description) <= 10000),
    activity_date TEXT NOT NULL,
    category TEXT NOT NULL CHECK (length(category) <= 80),
    completed INTEGER NOT NULL CHECK (completed IN (0, 1)),
    start_date TEXT,
    end_date TEXT,
    start_at INTEGER,
    end_at INTEGER,
    time_zone TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL CHECK (updated_at >= created_at),
    CHECK (
        (start_date IS NOT NULL AND end_date IS NOT NULL
         AND start_date = activity_date AND end_date > start_date
         AND start_at IS NULL AND end_at IS NULL AND time_zone IS NULL)
        OR
        (start_date IS NULL AND end_date IS NULL
         AND start_at IS NOT NULL AND end_at IS NOT NULL
         AND end_at > start_at AND time_zone IS NOT NULL)
    )
) STRICT;

CREATE INDEX calendar_events_activity_date ON calendar_events(activity_date, start_at, created_at, id);
CREATE INDEX calendar_events_all_day_start ON calendar_events(start_date) WHERE start_date IS NOT NULL;
CREATE INDEX calendar_events_timed_start ON calendar_events(start_at) WHERE start_at IS NOT NULL;
