CREATE TABLE tasks (
    id INTEGER PRIMARY KEY,
    generation INTEGER NOT NULL CHECK(generation >= 0),
    sequence INTEGER NOT NULL CHECK(sequence >= 0),
    state TEXT NOT NULL,
    priority INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
    url TEXT NOT NULL, final_url TEXT, directory TEXT NOT NULL, name TEXT NOT NULL,
    path TEXT, identity TEXT, validator TEXT,
    total INTEGER CHECK(total >= 0), error TEXT,
    retries INTEGER NOT NULL DEFAULT 0, digest TEXT,
    route_override INTEGER NOT NULL DEFAULT 0,
    route_info TEXT,
    rate_limit INTEGER NOT NULL DEFAULT 0 CHECK(rate_limit >= 0)
);
CREATE INDEX queue ON tasks(state,priority,created_at);
CREATE TABLE segments (
    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    segment_id INTEGER NOT NULL,
    start INTEGER NOT NULL CHECK(start >= 0),
    end INTEGER CHECK(end > start),
    committed INTEGER NOT NULL CHECK(committed >= start AND (end IS NULL OR committed <= end)),
    failures INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(task_id,segment_id)
);
CREATE TABLE runtime(id INTEGER PRIMARY KEY CHECK(id=1),dirty INTEGER NOT NULL,clean_exit INTEGER);
INSERT INTO runtime VALUES(1,0,NULL);
PRAGMA user_version=3;
