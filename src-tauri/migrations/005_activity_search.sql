CREATE TABLE tags (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
    name_key TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE activity_tags (
    activity_id TEXT NOT NULL REFERENCES calendar_events(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (activity_id, tag_id)
) STRICT;
CREATE INDEX activity_tags_tag ON activity_tags(tag_id, activity_id);
CREATE INDEX calendar_history_order ON calendar_events(activity_date, coalesce(start_at, -9223372036854775808), created_at, id);
CREATE INDEX calendar_history_title ON calendar_events(title COLLATE NOCASE, id);
CREATE INDEX calendar_history_updated ON calendar_events(updated_at, id);
CREATE INDEX calendar_history_category ON calendar_events(category, activity_date, coalesce(start_at, -9223372036854775808), created_at, id);

-- The search row ID is stable even if SQLite VACUUM renumbers journal row IDs.
CREATE TABLE activity_search_documents (
    id INTEGER PRIMARY KEY,
    activity_id TEXT NOT NULL UNIQUE REFERENCES calendar_events(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    category TEXT NOT NULL,
    tags TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE VIRTUAL TABLE activity_fts USING fts5(
    title, description, category, tags,
    content='activity_search_documents', content_rowid='id',
    tokenize='unicode61 remove_diacritics 2', prefix='2 3'
);

CREATE TRIGGER activity_search_document_insert AFTER INSERT ON activity_search_documents BEGIN
    INSERT INTO activity_fts(rowid,title,description,category,tags)
    VALUES (new.id,new.title,new.description,new.category,new.tags);
END;
CREATE TRIGGER activity_search_document_delete AFTER DELETE ON activity_search_documents BEGIN
    INSERT INTO activity_fts(activity_fts,rowid,title,description,category,tags)
    VALUES ('delete',old.id,old.title,old.description,old.category,old.tags);
END;
CREATE TRIGGER activity_search_document_update AFTER UPDATE ON activity_search_documents
WHEN old.title IS NOT new.title OR old.description IS NOT new.description
    OR old.category IS NOT new.category OR old.tags IS NOT new.tags BEGIN
    INSERT INTO activity_fts(activity_fts,rowid,title,description,category,tags)
    VALUES ('delete',old.id,old.title,old.description,old.category,old.tags);
    INSERT INTO activity_fts(rowid,title,description,category,tags)
    VALUES (new.id,new.title,new.description,new.category,new.tags);
END;

CREATE TRIGGER activity_search_insert AFTER INSERT ON calendar_events BEGIN
    INSERT INTO activity_search_documents(activity_id,title,description,category)
    VALUES (new.id,new.title,new.description,new.category);
END;
CREATE TRIGGER activity_search_update AFTER UPDATE OF title,description,category ON calendar_events
WHEN old.title IS NOT new.title OR old.description IS NOT new.description OR old.category IS NOT new.category BEGIN
    UPDATE activity_search_documents
    SET title=new.title, description=new.description, category=new.category WHERE activity_id=new.id;
END;

CREATE VIEW activity_search_tag_text AS
SELECT activity_tags.activity_id, group_concat(tags.name, ' ' ORDER BY tags.id) AS names
FROM activity_tags JOIN tags ON tags.id=activity_tags.tag_id GROUP BY activity_tags.activity_id;

CREATE TRIGGER activity_search_tag_insert AFTER INSERT ON activity_tags BEGIN
    UPDATE activity_search_documents SET tags=coalesce(
        (SELECT names FROM activity_search_tag_text WHERE activity_id=new.activity_id), '')
    WHERE activity_id=new.activity_id;
END;
CREATE TRIGGER activity_search_tag_delete AFTER DELETE ON activity_tags BEGIN
    UPDATE activity_search_documents SET tags=coalesce(
        (SELECT names FROM activity_search_tag_text WHERE activity_id=old.activity_id), '')
    WHERE activity_id=old.activity_id;
END;
CREATE TRIGGER activity_search_tag_rename AFTER UPDATE OF name ON tags WHEN old.name IS NOT new.name BEGIN
    UPDATE activity_search_documents SET tags=coalesce(
        (SELECT names FROM activity_search_tag_text WHERE activity_id=activity_search_documents.activity_id), '')
    WHERE activity_id IN (SELECT activity_id FROM activity_tags WHERE tag_id=new.id);
END;

INSERT INTO activity_search_documents(activity_id,title,description,category)
SELECT id,title,description,category FROM calendar_events;
