-- CamGuard initial schema. All timestamps are stored as UTC ISO-8601 strings.

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS camera_devices (
    instance_id TEXT PRIMARY KEY,
    friendly_name TEXT NOT NULL,
    manufacturer TEXT,
    is_insta360 INTEGER NOT NULL DEFAULT 0,
    first_seen TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    last_present INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS network_interfaces (
    name TEXT PRIMARY KEY,
    description TEXT,
    ipv4 TEXT,
    gateway TEXT,
    interface_type TEXT,
    is_up INTEGER NOT NULL DEFAULT 0,
    last_seen TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS network_samples (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts TEXT NOT NULL,
    interface_name TEXT,
    gateway_ok INTEGER NOT NULL,
    internet_ok INTEGER NOT NULL,
    dns_ok INTEGER NOT NULL,
    https_ok INTEGER NOT NULL,
    latency_ms REAL,
    jitter_ms REAL,
    loss_pct REAL,
    dns_ms REAL,
    https_ms REAL,
    status TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_network_samples_ts ON network_samples (ts);

CREATE TABLE IF NOT EXISTS meeting_applications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    process_names TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS system_events (
    id TEXT PRIMARY KEY,
    ts TEXT NOT NULL,
    mono_ms INTEGER,
    category TEXT NOT NULL,
    severity TEXT NOT NULL,
    component TEXT NOT NULL,
    message TEXT NOT NULL,
    metadata TEXT,
    incident_id TEXT,
    recovery_status TEXT
);
CREATE INDEX IF NOT EXISTS idx_system_events_ts ON system_events (ts);
CREATE INDEX IF NOT EXISTS idx_system_events_incident ON system_events (incident_id);
CREATE INDEX IF NOT EXISTS idx_system_events_category ON system_events (category, severity);

CREATE TABLE IF NOT EXISTS incidents (
    id TEXT PRIMARY KEY,
    started_at TEXT NOT NULL,
    closed_at TEXT,
    classification TEXT NOT NULL,
    status TEXT NOT NULL,
    summary TEXT NOT NULL,
    confidence REAL NOT NULL,
    camera_name TEXT,
    camera_instance_id TEXT,
    evidence_count INTEGER NOT NULL DEFAULT 0,
    factors_json TEXT NOT NULL DEFAULT '[]',
    acknowledged INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_incidents_started ON incidents (started_at);

CREATE TABLE IF NOT EXISTS recovery_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    incident_id TEXT NOT NULL REFERENCES incidents (id) ON DELETE CASCADE,
    level INTEGER NOT NULL,
    action TEXT NOT NULL,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    outcome TEXT NOT NULL,
    detail TEXT
);
CREATE INDEX IF NOT EXISTS idx_recovery_attempts_incident ON recovery_attempts (incident_id);

CREATE TABLE IF NOT EXISTS diagnostic_reports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    kind TEXT NOT NULL,
    path TEXT,
    summary TEXT
);

-- Seed default meeting applications used by the meeting detector.
INSERT INTO meeting_applications (name, kind, process_names, enabled)
SELECT 'Microsoft Teams', 'teams', '["Teams.exe","ms-teams.exe"]', 1
WHERE NOT EXISTS (SELECT 1 FROM meeting_applications);

INSERT INTO meeting_applications (name, kind, process_names, enabled)
SELECT 'Zoom', 'zoom', '["Zoom.exe"]', 1
WHERE (SELECT COUNT(*) FROM meeting_applications) = 1;

INSERT INTO meeting_applications (name, kind, process_names, enabled)
SELECT 'Google Chrome (possible Google Meet)', 'browser', '["chrome.exe"]', 1
WHERE (SELECT COUNT(*) FROM meeting_applications) = 2;

INSERT INTO meeting_applications (name, kind, process_names, enabled)
SELECT 'Microsoft Edge (possible Teams / Meets)', 'browser', '["msedge.exe"]', 1
WHERE (SELECT COUNT(*) FROM meeting_applications) = 3;

INSERT INTO meeting_applications (name, kind, process_names, enabled)
SELECT 'OBS Studio', 'studio', '["obs64.exe","obs32.exe"]', 1
WHERE (SELECT COUNT(*) FROM meeting_applications) = 4;
