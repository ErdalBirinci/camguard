//! Database queries. All timestamps are UTC RFC 3339 strings in the database.

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::Value;
use sqlx::sqlite::SqliteRow;
use sqlx::{QueryBuilder, Row, Sqlite, SqlitePool};

use crate::models::*;

pub fn ts_to_str(ts: DateTime<Utc>) -> String {
    ts.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}

#[derive(Debug, Clone)]
pub struct IncidentRow {
    pub id: String,
    pub started_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub classification: Classification,
    pub status: String,
    pub summary: String,
    pub confidence: f64,
    pub camera_name: Option<String>,
    pub camera_instance_id: Option<String>,
    pub evidence_count: i64,
    pub factors: Vec<DiagnosisFactor>,
    pub acknowledged: bool,
}

impl IncidentRow {
    pub fn to_summary(&self) -> IncidentSummary {
        IncidentSummary {
            id: self.id.clone(),
            started_at: ts_to_str(self.started_at),
            closed_at: self.closed_at.map(ts_to_str),
            classification: self.classification.as_str().to_string(),
            classification_label: self.classification.label().to_string(),
            status: self.status.clone(),
            status_label: incident_status_label(&self.status).to_string(),
            summary: self.summary.clone(),
            confidence: self.confidence,
            camera_name: self.camera_name.clone(),
            evidence_count: self.evidence_count,
            acknowledged: self.acknowledged,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RecoveryStats {
    pub attempts_total: u32,
    pub successes: u32,
    pub incidents_total: u32,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
}

fn row_to_event(row: &SqliteRow) -> EventItem {
    let metadata_raw: Option<String> = row.try_get("metadata").ok().flatten();
    let metadata = metadata_raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    EventItem {
        id: row.try_get("id").unwrap_or_default(),
        ts: row.try_get("ts").unwrap_or_default(),
        category: row.try_get("category").unwrap_or_default(),
        severity: row.try_get("severity").unwrap_or_default(),
        component: row.try_get("component").unwrap_or_default(),
        message: row.try_get("message").unwrap_or_default(),
        metadata,
        incident_id: row.try_get("incident_id").ok().flatten(),
        recovery_status: row.try_get("recovery_status").ok().flatten(),
    }
}

fn row_to_incident(row: &SqliteRow) -> IncidentRow {
    let factors_raw: String = row.try_get("factors_json").unwrap_or_else(|_| "[]".into());
    let factors: Vec<DiagnosisFactor> = serde_json::from_str(&factors_raw).unwrap_or_default();
    let started: String = row.try_get("started_at").unwrap_or_default();
    let closed: Option<String> = row.try_get("closed_at").ok().flatten();
    let classification: String = row.try_get("classification").unwrap_or_default();
    IncidentRow {
        id: row.try_get("id").unwrap_or_default(),
        started_at: parse_ts(&started).unwrap_or_else(Utc::now),
        closed_at: closed.as_deref().and_then(parse_ts),
        classification: Classification::from_str(&classification),
        status: row.try_get("status").unwrap_or_default(),
        summary: row.try_get("summary").unwrap_or_default(),
        confidence: row.try_get("confidence").unwrap_or(0.0),
        camera_name: row.try_get("camera_name").ok().flatten(),
        camera_instance_id: row.try_get("camera_instance_id").ok().flatten(),
        evidence_count: row.try_get("evidence_count").unwrap_or(0),
        factors,
        acknowledged: row.try_get::<i64, _>("acknowledged").unwrap_or(0) != 0,
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

pub async fn load_setting(pool: &SqlitePool, key: &str) -> Option<String> {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

pub async fn save_setting(pool: &SqlitePool, key: &str, value: &str, now: DateTime<Utc>) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO settings (key, value, updated_at) VALUES (?, ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(value)
    .bind(ts_to_str(now))
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Camera devices
// ---------------------------------------------------------------------------

pub async fn upsert_camera_device(
    pool: &SqlitePool,
    device: &CameraDevice,
    present: bool,
    now: DateTime<Utc>,
) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO camera_devices (instance_id, friendly_name, manufacturer, is_insta360, first_seen, last_seen, last_present)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(instance_id) DO UPDATE SET
           friendly_name = excluded.friendly_name,
           manufacturer = excluded.manufacturer,
           is_insta360 = excluded.is_insta360,
           last_seen = excluded.last_seen,
           last_present = excluded.last_present",
    )
    .bind(&device.instance_id)
    .bind(&device.friendly_name)
    .bind(&device.manufacturer)
    .bind(device.is_insta360 as i64)
    .bind(ts_to_str(now))
    .bind(ts_to_str(now))
    .bind(present as i64)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Mark every known camera as absent (called at startup before the first enumeration).
pub async fn mark_all_cameras_absent(pool: &SqlitePool) -> Result<(), String> {
    sqlx::query("UPDATE camera_devices SET last_present = 0")
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn list_camera_devices(pool: &SqlitePool) -> Vec<(CameraDevice, bool)> {
    let rows = sqlx::query(
        "SELECT instance_id, friendly_name, manufacturer, is_insta360, first_seen, last_seen, last_present
         FROM camera_devices ORDER BY is_insta360 DESC, friendly_name ASC",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    rows.iter()
        .map(|row| {
            (
                CameraDevice {
                    instance_id: row.try_get("instance_id").unwrap_or_default(),
                    friendly_name: row.try_get("friendly_name").unwrap_or_default(),
                    manufacturer: row.try_get("manufacturer").ok().flatten(),
                    is_insta360: row.try_get::<i64, _>("is_insta360").unwrap_or(0) != 0,
                    present: row.try_get::<i64, _>("last_present").unwrap_or(0) != 0,
                    is_preferred: false,
                    first_seen: row.try_get("first_seen").unwrap_or_default(),
                    last_seen: row.try_get("last_seen").unwrap_or_default(),
                    visible_to_capture_stack: None,
                },
                row.try_get::<i64, _>("last_present").unwrap_or(0) != 0,
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

pub async fn insert_network_sample(
    pool: &SqlitePool,
    ts: DateTime<Utc>,
    sample: &NetworkSample,
    status: &str,
) {
    let _ = sqlx::query(
        "INSERT INTO network_samples (ts, interface_name, gateway_ok, internet_ok, dns_ok, https_ok, latency_ms, jitter_ms, loss_pct, dns_ms, https_ms, status)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(ts_to_str(ts))
    .bind(&sample.interface_name)
    .bind(sample.gateway_ok as i64)
    .bind(sample.internet_ok as i64)
    .bind(sample.dns_ok as i64)
    .bind(sample.https_ok as i64)
    .bind(sample.latency_ms)
    .bind(sample.jitter_ms)
    .bind(sample.loss_pct)
    .bind(sample.dns_ms)
    .bind(sample.https_ms)
    .bind(status)
    .execute(pool)
    .await;
}

pub async fn network_chart(pool: &SqlitePool, minutes: i64) -> Vec<NetworkPoint> {
    let cutoff = Utc::now() - Duration::minutes(minutes.clamp(1, 60 * 24 * 7));
    let rows = sqlx::query(
        "SELECT ts, latency_ms, jitter_ms, loss_pct, dns_ms, https_ms, status
         FROM network_samples WHERE ts >= ? ORDER BY ts ASC LIMIT 6000",
    )
    .bind(ts_to_str(cutoff))
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    rows.iter()
        .map(|row| NetworkPoint {
            ts: row.try_get("ts").unwrap_or_default(),
            latency_ms: row.try_get("latency_ms").ok().flatten(),
            jitter_ms: row.try_get("jitter_ms").ok().flatten(),
            loss_pct: row.try_get("loss_pct").ok().flatten(),
            dns_ms: row.try_get("dns_ms").ok().flatten(),
            https_ms: row.try_get("https_ms").ok().flatten(),
            status: row.try_get("status").unwrap_or_default(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

pub async fn insert_event(pool: &SqlitePool, event: &EventItem, mono_ms: Option<i64>) -> Result<(), String> {
    let metadata = event.metadata.as_ref().map(|m| m.to_string());
    sqlx::query(
        "INSERT INTO system_events (id, ts, mono_ms, category, severity, component, message, metadata, incident_id, recovery_status)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&event.id)
    .bind(&event.ts)
    .bind(mono_ms)
    .bind(&event.category)
    .bind(&event.severity)
    .bind(&event.component)
    .bind(&event.message)
    .bind(metadata)
    .bind(&event.incident_id)
    .bind(&event.recovery_status)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn set_event_incident(pool: &SqlitePool, event_id: &str, incident_id: &str) {
    let _ = sqlx::query("UPDATE system_events SET incident_id = ? WHERE id = ?")
        .bind(incident_id)
        .bind(event_id)
        .execute(pool)
        .await;
}

pub async fn list_events(pool: &SqlitePool, filter: &EventFilter) -> Vec<EventItem> {
    let mut qb = QueryBuilder::<Sqlite>::new(
        "SELECT id, ts, category, severity, component, message, metadata, incident_id, recovery_status FROM system_events WHERE 1=1",
    );
    if let Some(from) = &filter.from {
        qb.push(" AND ts >= ").push_bind(from.clone());
    }
    if let Some(to) = &filter.to {
        qb.push(" AND ts <= ").push_bind(to.clone());
    }
    if let Some(list) = &filter.severities {
        if !list.is_empty() {
            qb.push(" AND severity IN (");
            let mut sep = qb.separated(", ");
            for v in list {
                sep.push_bind(v.clone());
            }
            qb.push(")");
        }
    }
    if let Some(list) = &filter.categories {
        if !list.is_empty() {
            qb.push(" AND category IN (");
            let mut sep = qb.separated(", ");
            for v in list {
                sep.push_bind(v.clone());
            }
            qb.push(")");
        }
    }
    if let Some(list) = &filter.components {
        if !list.is_empty() {
            qb.push(" AND component IN (");
            let mut sep = qb.separated(", ");
            for v in list {
                sep.push_bind(v.clone());
            }
            qb.push(")");
        }
    }
    if let Some(search) = &filter.search {
        let s = search.trim();
        if !s.is_empty() {
            let pattern = format!("%{}%", s.replace('%', "\\%").replace('_', "\\_"));
            qb.push(" AND (message LIKE ").push_bind(pattern.clone());
            qb.push(" ESCAPE '\\' OR component LIKE ").push_bind(pattern);
            qb.push(" ESCAPE '\\')");
        }
    }
    qb.push(" ORDER BY ts DESC LIMIT ").push_bind(filter.limit.unwrap_or(500).clamp(1, 5000) as i64);
    let rows = qb.build().fetch_all(pool).await.unwrap_or_default();
    rows.iter().map(row_to_event).collect()
}

/// Every event, newest first (used for exports and reports).
pub async fn all_events(pool: &SqlitePool, since: Option<DateTime<Utc>>) -> Vec<EventItem> {
    let rows = match since {
        Some(since) => {
            sqlx::query("SELECT id, ts, category, severity, component, message, metadata, incident_id, recovery_status FROM system_events WHERE ts >= ? ORDER BY ts ASC")
                .bind(ts_to_str(since))
                .fetch_all(pool)
                .await
                .unwrap_or_default()
        }
        None => {
            sqlx::query("SELECT id, ts, category, severity, component, message, metadata, incident_id, recovery_status FROM system_events ORDER BY ts ASC")
                .fetch_all(pool)
                .await
                .unwrap_or_default()
        }
    };
    rows.iter().map(row_to_event).collect()
}

pub async fn event_kinds_since(pool: &SqlitePool, since: DateTime<Utc>) -> Vec<(DateTime<Utc>, String)> {
    let rows = sqlx::query(
        "SELECT ts, metadata FROM system_events
         WHERE ts >= ? AND metadata IS NOT NULL
           AND category IN ('camera','device','recovery','network')",
    )
    .bind(ts_to_str(since))
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut out = Vec::new();
    for row in rows {
        let ts: String = row.try_get("ts").unwrap_or_default();
        let meta: Option<String> = row.try_get("metadata").ok().flatten();
        if let (Some(ts), Some(meta)) = (parse_ts(&ts), meta) {
            if let Ok(v) = serde_json::from_str::<Value>(&meta) {
                if let Some(kind) = v.get("kind").and_then(|k| k.as_str()) {
                    out.push((ts, kind.to_string()));
                }
            }
        }
    }
    out
}

pub async fn count_event_kind_since(pool: &SqlitePool, since: DateTime<Utc>, kind: &str, category: &str) -> u32 {
    let pattern = format!("%\"kind\":\"{}\"%", kind);
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM system_events WHERE ts >= ? AND category = ? AND metadata LIKE ?",
    )
    .bind(ts_to_str(since))
    .bind(category)
    .bind(pattern)
    .fetch_one(pool)
    .await
    .unwrap_or(0);
    count.max(0) as u32
}

// ---------------------------------------------------------------------------
// Incidents
// ---------------------------------------------------------------------------

/// Close incidents that were still open when the previous CamGuard process ended, so they do
/// not stay "Under investigation" forever after a restart or crash.
pub async fn close_stale_incidents(pool: &SqlitePool, now: DateTime<Utc>) -> u64 {
    sqlx::query("UPDATE incidents SET status = 'unresolved', closed_at = ? WHERE closed_at IS NULL")
    .bind(ts_to_str(now))
    .execute(pool)
    .await
    .map(|r| r.rows_affected())
    .unwrap_or(0)
}

pub async fn insert_incident(pool: &SqlitePool, inc: &IncidentRow) -> Result<(), String> {
    let factors = serde_json::to_string(&inc.factors).unwrap_or_else(|_| "[]".into());
    sqlx::query(
        "INSERT INTO incidents (id, started_at, closed_at, classification, status, summary, confidence, camera_name, camera_instance_id, evidence_count, factors_json, acknowledged)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&inc.id)
    .bind(ts_to_str(inc.started_at))
    .bind(inc.closed_at.map(ts_to_str))
    .bind(inc.classification.as_str())
    .bind(&inc.status)
    .bind(&inc.summary)
    .bind(inc.confidence)
    .bind(&inc.camera_name)
    .bind(&inc.camera_instance_id)
    .bind(inc.evidence_count)
    .bind(factors)
    .bind(inc.acknowledged as i64)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn update_incident(pool: &SqlitePool, inc: &IncidentRow) -> Result<(), String> {
    let factors = serde_json::to_string(&inc.factors).unwrap_or_else(|_| "[]".into());
    sqlx::query(
        "UPDATE incidents SET started_at = ?, closed_at = ?, classification = ?, status = ?, summary = ?, confidence = ?,
           camera_name = ?, camera_instance_id = ?, evidence_count = ?, factors_json = ?, acknowledged = ? WHERE id = ?",
    )
    .bind(ts_to_str(inc.started_at))
    .bind(inc.closed_at.map(ts_to_str))
    .bind(inc.classification.as_str())
    .bind(&inc.status)
    .bind(&inc.summary)
    .bind(inc.confidence)
    .bind(&inc.camera_name)
    .bind(&inc.camera_instance_id)
    .bind(inc.evidence_count)
    .bind(factors)
    .bind(inc.acknowledged as i64)
    .bind(&inc.id)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn list_incidents(pool: &SqlitePool, filter: &IncidentFilter) -> Vec<IncidentSummary> {
    let mut qb = QueryBuilder::<Sqlite>::new("SELECT * FROM incidents WHERE 1=1");
    if let Some(from) = &filter.from {
        qb.push(" AND started_at >= ").push_bind(from.clone());
    }
    if let Some(to) = &filter.to {
        qb.push(" AND started_at <= ").push_bind(to.clone());
    }
    if let Some(list) = &filter.statuses {
        if !list.is_empty() {
            qb.push(" AND status IN (");
            let mut sep = qb.separated(", ");
            for v in list {
                sep.push_bind(v.clone());
            }
            qb.push(")");
        }
    }
    if let Some(list) = &filter.classifications {
        if !list.is_empty() {
            qb.push(" AND classification IN (");
            let mut sep = qb.separated(", ");
            for v in list {
                sep.push_bind(v.clone());
            }
            qb.push(")");
        }
    }
    if let Some(search) = &filter.search {
        let s = search.trim();
        if !s.is_empty() {
            let pattern = format!("%{}%", s.replace('%', "\\%").replace('_', "\\_"));
            qb.push(" AND (summary LIKE ").push_bind(pattern.clone());
            qb.push(" ESCAPE '\\' OR camera_name LIKE ").push_bind(pattern.clone());
            qb.push(" ESCAPE '\\' OR classification LIKE ").push_bind(pattern);
            qb.push(" ESCAPE '\\')");
        }
    }
    qb.push(" ORDER BY started_at DESC LIMIT ")
        .push_bind(filter.limit.unwrap_or(200).clamp(1, 2000) as i64);
    let rows = qb.build().fetch_all(pool).await.unwrap_or_default();
    rows.iter().map(|r| row_to_incident(r).to_summary()).collect()
}

pub async fn all_incidents(pool: &SqlitePool, since: Option<DateTime<Utc>>) -> Vec<IncidentRow> {
    let rows = match since {
        Some(since) => {
            sqlx::query("SELECT * FROM incidents WHERE started_at >= ? ORDER BY started_at ASC")
                .bind(ts_to_str(since))
                .fetch_all(pool)
                .await
                .unwrap_or_default()
        }
        None => sqlx::query("SELECT * FROM incidents ORDER BY started_at ASC")
            .fetch_all(pool)
            .await
            .unwrap_or_default(),
    };
    rows.iter().map(row_to_incident).collect()
}

pub async fn get_incident_row(pool: &SqlitePool, id: &str) -> Option<IncidentRow> {
    let row = sqlx::query("SELECT * FROM incidents WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()?;
    Some(row_to_incident(&row))
}

pub async fn get_incident_events(pool: &SqlitePool, incident_id: &str) -> Vec<EventItem> {
    let rows = sqlx::query(
        "SELECT id, ts, category, severity, component, message, metadata, incident_id, recovery_status
         FROM system_events WHERE incident_id = ? ORDER BY ts ASC, rowid ASC",
    )
    .bind(incident_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    rows.iter().map(row_to_event).collect()
}

pub async fn acknowledge_incident(pool: &SqlitePool, id: &str) -> Result<(), String> {
    sqlx::query("UPDATE incidents SET acknowledged = 1 WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Recovery attempts
// ---------------------------------------------------------------------------

pub async fn insert_recovery_attempt(
    pool: &SqlitePool,
    incident_id: &str,
    level: i64,
    action: &str,
    started_at: DateTime<Utc>,
    outcome: &str,
    detail: &str,
) -> i64 {
    let res = sqlx::query(
        "INSERT INTO recovery_attempts (incident_id, level, action, started_at, outcome, detail) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(incident_id)
    .bind(level)
    .bind(action)
    .bind(ts_to_str(started_at))
    .bind(outcome)
    .bind(detail)
    .execute(pool)
    .await;
    match res {
        Ok(r) => r.last_insert_rowid(),
        Err(e) => {
            crate::log_warn!("database", "insert_recovery_attempt failed: {e}");
            0
        }
    }
}

pub async fn finish_recovery_attempt(
    pool: &SqlitePool,
    id: i64,
    finished_at: DateTime<Utc>,
    outcome: &str,
    detail: &str,
) {
    if id == 0 {
        return;
    }
    let _ = sqlx::query("UPDATE recovery_attempts SET finished_at = ?, outcome = ?, detail = ? WHERE id = ?")
        .bind(ts_to_str(finished_at))
        .bind(outcome)
        .bind(detail)
        .bind(id)
        .execute(pool)
        .await;
}

pub async fn get_incident_attempts(pool: &SqlitePool, incident_id: &str) -> Vec<RecoveryAttempt> {
    let rows = sqlx::query(
        "SELECT id, incident_id, level, action, started_at, finished_at, outcome, detail
         FROM recovery_attempts WHERE incident_id = ? ORDER BY id ASC",
    )
    .bind(incident_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    rows.iter()
        .map(|row| RecoveryAttempt {
            id: row.try_get("id").unwrap_or(0),
            incident_id: row.try_get("incident_id").unwrap_or_default(),
            level: row.try_get("level").unwrap_or(0),
            action: row.try_get("action").unwrap_or_default(),
            started_at: row.try_get("started_at").unwrap_or_default(),
            finished_at: row.try_get("finished_at").ok().flatten(),
            outcome: row.try_get("outcome").unwrap_or_default(),
            detail: row.try_get("detail").ok().flatten().unwrap_or_default(),
        })
        .collect()
}

pub async fn recovery_stats(pool: &SqlitePool) -> RecoveryStats {
    let attempts_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM recovery_attempts")
        .fetch_one(pool)
        .await
        .unwrap_or(0);
    let last_attempt_raw: Option<String> =
        sqlx::query_scalar("SELECT MAX(started_at) FROM recovery_attempts")
            .fetch_one(pool)
            .await
            .ok()
            .flatten();
    let total_incidents: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM incidents")
        .fetch_one(pool)
        .await
        .unwrap_or(0);
    let recovered: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM incidents WHERE status IN ('recovered','recovered_unverified')")
            .fetch_one(pool)
            .await
            .unwrap_or(0);
    let last_success_raw: Option<String> = sqlx::query_scalar(
        "SELECT MAX(closed_at) FROM incidents WHERE status IN ('recovered','recovered_unverified')",
    )
    .fetch_one(pool)
    .await
    .ok()
    .flatten();
    RecoveryStats {
        attempts_total: attempts_total.max(0) as u32,
        successes: recovered.max(0) as u32,
        incidents_total: total_incidents.max(0) as u32,
        last_attempt_at: last_attempt_raw.as_deref().and_then(parse_ts),
        last_success_at: last_success_raw.as_deref().and_then(parse_ts),
    }
}

// ---------------------------------------------------------------------------
// Charts
// ---------------------------------------------------------------------------

pub async fn incident_dates(pool: &SqlitePool, days: i64) -> Vec<DateTime<Utc>> {
    let cutoff = Utc::now() - Duration::days(days.clamp(1, 365));
    let rows: Vec<String> = sqlx::query_scalar("SELECT started_at FROM incidents WHERE started_at >= ?")
        .bind(ts_to_str(cutoff))
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    rows.iter().filter_map(|s| parse_ts(s)).collect()
}

// ---------------------------------------------------------------------------
// Retention
// ---------------------------------------------------------------------------

pub async fn prune(
    pool: &SqlitePool,
    retention_days: i64,
    sample_retention_hours: i64,
    now: DateTime<Utc>,
) -> (u64, u64) {
    let event_cutoff = ts_to_str(now - Duration::days(retention_days.max(1)));
    let sample_cutoff = ts_to_str(now - Duration::hours(sample_retention_hours.max(1)));
    let a = sqlx::query("DELETE FROM system_events WHERE ts < ?")
        .bind(&event_cutoff)
        .execute(pool)
        .await
        .map(|r| r.rows_affected())
        .unwrap_or(0);
    let b = sqlx::query("DELETE FROM network_samples WHERE ts < ?")
        .bind(&sample_cutoff)
        .execute(pool)
        .await
        .map(|r| r.rows_affected())
        .unwrap_or(0);
    // Incidents closed long ago are removed with their recovery attempts (ON DELETE CASCADE).
    let _ = sqlx::query("DELETE FROM incidents WHERE closed_at IS NOT NULL AND closed_at < ?")
        .bind(&event_cutoff)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM diagnostic_reports WHERE created_at < ?")
        .bind(&event_cutoff)
        .execute(pool)
        .await;
    (a, b)
}

pub async fn insert_diagnostic_report(
    pool: &SqlitePool,
    created_at: DateTime<Utc>,
    kind: &str,
    path: Option<&str>,
    summary: &str,
) {
    let _ = sqlx::query("INSERT INTO diagnostic_reports (created_at, kind, path, summary) VALUES (?, ?, ?, ?)")
        .bind(ts_to_str(created_at))
        .bind(kind)
        .bind(path)
        .bind(summary)
        .execute(pool)
        .await;
}

pub async fn count_incidents_on_or_after(pool: &SqlitePool, since: DateTime<Utc>) -> u32 {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM incidents WHERE started_at >= ?")
        .bind(ts_to_str(since))
        .fetch_one(pool)
        .await
        .unwrap_or(0);
    n.max(0) as u32
}
