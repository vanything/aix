CREATE TABLE session (
    id           TEXT PRIMARY KEY NOT NULL,
    project      TEXT NOT NULL,
    directory    TEXT NOT NULL,
    title        TEXT,
    time_created INTEGER NOT NULL,
    time_updated INTEGER NOT NULL
);

CREATE INDEX session_project_updated ON session(project, time_updated DESC);

CREATE TABLE message (
    session_id   TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
    seq          INTEGER NOT NULL,
    role         TEXT NOT NULL,
    data         TEXT NOT NULL,
    time_created INTEGER NOT NULL,
    PRIMARY KEY (session_id, seq)
) WITHOUT ROWID;

CREATE TABLE audit (
    id           INTEGER PRIMARY KEY,
    time_created INTEGER NOT NULL,
    project      TEXT,
    session_id   TEXT,
    capability   TEXT NOT NULL,
    action       TEXT NOT NULL,
    resource     TEXT NOT NULL,
    decision     TEXT NOT NULL,
    reason       TEXT
);

CREATE INDEX audit_session ON audit(session_id, id);

CREATE INDEX audit_project ON audit(project, id);
