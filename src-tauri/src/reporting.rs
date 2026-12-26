//! Diagnostic reports and user-initiated exports (CSV, JSON, Markdown report).
//! All exports are written only when the user requests them.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use sqlx::Row;

use crate::database::repo::{self, IncidentRow};
use crate::database::Db;
use crate::log_info;
use crate::models::*;
use crate::settings::Settings;

fn now_stamp(now: DateTime<Utc>) -> String {
    now.format("%Y%m%d-%H%M%S").to_string()
}

fn csv_escape(value: &str) -> String {
    // Neutralise spreadsheet formula prefixes (=, +, -, @) in free-text cells.
    let value = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

fn md_escape(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

pub async fn incident_detail(db: &Db, id: &str) -> Option<IncidentDetail> {
    let row = repo::get_incident_row(&db.pool, id).await?;
    let events = repo::get_incident_events(&db.pool, id).await;
    let attempts = repo::get_incident_attempts(&db.pool, id).await;
    let mut detail = IncidentDetail {
        incident: row.to_summary(),
        events,
        recovery_attempts: attempts,
        factors: row.factors.clone(),
        report_text: String::new(),
    };
    detail.report_text = render_incident_report(&detail, &row);
    Some(detail)
}

pub fn render_incident_report(detail: &IncidentDetail, row: &IncidentRow) -> String {
    let mut out = String::new();
    out.push_str("# CamGuard Incident Report\n\n");
    out.push_str(&format!("- **Incident ID:** {}\n", detail.incident.id));
    out.push_str(&format!("- **Started (UTC):** {}\n", detail.incident.started_at));
    out.push_str(&format!(
        "- **Closed (UTC):** {}\n",
        detail.incident.closed_at.clone().unwrap_or_else(|| "Still open".into())
    ));
    out.push_str(&format!(
        "- **Camera:** {}\n",
        detail.incident.camera_name.clone().unwrap_or_else(|| "Unknown".into())
    ));
    out.push_str(&format!(
        "- **Classification:** {} ({}) — confidence {:.0}%\n",
        detail.incident.classification_label,
        detail.incident.classification,
        detail.incident.confidence * 100.0
    ));
    out.push_str(&format!("- **Status:** {}\n\n", detail.incident.status_label));
    out.push_str("## Summary\n\n");
    out.push_str(&detail.incident.summary);
    out.push_str("\n\n> A classification is an evidence-based assessment. It is not a confirmed root cause unless the evidence states it directly.\n\n");

    out.push_str("## Diagnosis Factors\n\n");
    out.push_str("| Category | Role | Confidence | Evidence |\n|---|---|---:|---|\n");
    for f in &detail.factors {
        out.push_str(&format!(
            "| {} | {} | {:.0}% | {} |\n",
            md_escape(&f.label),
            md_escape(&f.role),
            f.confidence * 100.0,
            md_escape(&f.description)
        ));
    }
    out.push_str("\n## Event Timeline\n\n");
    if detail.events.is_empty() {
        out.push_str("No linked events were recorded.\n");
    } else {
        out.push_str("| Time (UTC) | Category | Severity | Component | Event |\n|---|---|---|---|---|\n");
        for e in &detail.events {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                e.ts,
                md_escape(&e.category),
                md_escape(&e.severity),
                md_escape(&e.component),
                md_escape(&e.message)
            ));
        }
    }
    out.push_str("\n## Recovery Attempts\n\n");
    if detail.recovery_attempts.is_empty() {
        out.push_str("No recovery actions were recorded for this incident.\n");
    } else {
        out.push_str("| # | Level | Action | Started (UTC) | Outcome | Detail |\n|---|---:|---|---|---|---|\n");
        for a in &detail.recovery_attempts {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                a.id,
                a.level,
                md_escape(&a.action),
                a.started_at,
                md_escape(&a.outcome),
                md_escape(&a.detail)
            ));
        }
    }
    out.push_str("\n## Privacy\n\n");
    out.push_str("This report contains only technical monitoring events. CamGuard never captures or stores camera images, microphone audio or meeting content.\n");
    if let Some(instance) = &row.camera_instance_id {
        out.push_str(&format!("\nDevice instance ID: `{instance}`\n"));
    }
    out
}

pub async fn build_diagnostic_report(db: &Db, settings: &Settings, app_version: &str, now: DateTime<Utc>) -> String {
    let pool = &db.pool;
    let mut out = String::new();
    out.push_str("# CamGuard Diagnostic Report\n\n");
    out.push_str(&format!("- **Generated (UTC):** {}\n", repo::ts_to_str(now)));
    out.push_str(&format!("- **CamGuard version:** {app_version}\n"));
    out.push_str(&format!(
        "- **Operating system:** {} ({})\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    out.push_str(&format!("- **Simulation mode:** {}\n\n", if settings.simulation_mode { "ON (data is simulated)" } else { "off" }));

    let incidents = repo::all_incidents(pool, None).await;
    let events = repo::all_events(pool, None).await;
    let recovered = incidents
        .iter()
        .filter(|i| matches!(i.status.as_str(), "recovered" | "recovered_unverified"))
        .count();
    let unresolved = incidents.iter().filter(|i| i.status == "unresolved").count();
    out.push_str("## Overview\n\n");
    out.push_str(&format!("- Incidents recorded: {}\n", incidents.len()));
    out.push_str(&format!("- Recovered incidents: {recovered}\n"));
    out.push_str(&format!("- Unresolved incidents: {unresolved}\n"));
    out.push_str(&format!("- System events recorded: {}\n\n", events.len()));

    // Network statistics over the last 24 hours.
    let cutoff = repo::ts_to_str(now - Duration::hours(24));
    if let Ok(row) = sqlx::query(
        "SELECT COUNT(*) AS n, AVG(latency_ms) AS avg_lat, MIN(latency_ms) AS min_lat, MAX(latency_ms) AS max_lat,
                AVG(jitter_ms) AS avg_jitter, AVG(loss_pct) AS avg_loss,
                SUM(CASE WHEN status != 'healthy' THEN 1 ELSE 0 END) AS bad
         FROM network_samples WHERE ts >= ?",
    )
    .bind(&cutoff)
    .fetch_one(pool)
    .await
    {
        let n: i64 = row.try_get("n").unwrap_or(0);
        out.push_str("## Network Samples (last 24 hours)\n\n");
        if n == 0 {
            out.push_str("No network samples recorded.\n\n");
        } else {
            let avg_lat: Option<f64> = row.try_get("avg_lat").ok().flatten();
            let min_lat: Option<f64> = row.try_get("min_lat").ok().flatten();
            let max_lat: Option<f64> = row.try_get("max_lat").ok().flatten();
            let avg_jitter: Option<f64> = row.try_get("avg_jitter").ok().flatten();
            let avg_loss: Option<f64> = row.try_get("avg_loss").ok().flatten();
            let bad: i64 = row.try_get("bad").unwrap_or(0);
            let fmt = |v: Option<f64>, unit: &str| v.map(|x| format!("{x:.1}{unit}")).unwrap_or_else(|| "n/a".into());
            out.push_str(&format!("- Samples: {n}\n"));
            out.push_str(&format!("- Latency: average {}, minimum {}, maximum {}\n", fmt(avg_lat, " ms"), fmt(min_lat, " ms"), fmt(max_lat, " ms")));
            out.push_str(&format!("- Jitter: average {}\n", fmt(avg_jitter, " ms")));
            out.push_str(&format!("- Packet loss: average {}\n", fmt(avg_loss, "%")));
            out.push_str(&format!("- Samples with warning or critical status: {bad} ({:.1}%)\n\n", bad as f64 / n as f64 * 100.0));
        }
    }

    out.push_str("## Configuration\n\n");
    out.push_str(&format!(
        "- Network interval: {} ms; thresholds: latency warn {:.0} ms / crit {:.0} ms, jitter warn {:.0} ms / crit {:.0} ms, loss warn {:.1}% / crit {:.1}%, outage warn {:.0} s / crit {:.0} s\n",
        settings.network.interval_ms,
        settings.network.thresholds.latency_warn_ms,
        settings.network.thresholds.latency_crit_ms,
        settings.network.thresholds.jitter_warn_ms,
        settings.network.thresholds.jitter_crit_ms,
        settings.network.thresholds.loss_warn_pct,
        settings.network.thresholds.loss_crit_pct,
        settings.network.thresholds.outage_warn_seconds,
        settings.network.thresholds.outage_crit_seconds,
    ));
    out.push_str(&format!(
        "- Camera poll interval: {} ms; disconnect debounce: {} ms; stream verification: {}\n",
        settings.camera.poll_interval_ms,
        settings.camera.disconnect_debounce_ms,
        if settings.camera.verification_enabled { "enabled" } else { "disabled" }
    ));
    out.push_str(&format!(
        "- Recovery: automatic {}; controller restart {}; advanced device recovery {}; max retries {}; cooldown {} s; meeting-safe mode {}\n",
        settings.recovery.auto_recovery_enabled,
        settings.recovery.controller_restart_allowed,
        settings.recovery.advanced_usb_recovery_allowed,
        settings.recovery.max_retries,
        settings.recovery.cooldown_seconds,
        settings.recovery.meeting_safe_mode
    ));
    out.push_str(&format!(
        "- Retention: {} days; network sample retention: {} hours\n\n",
        settings.logging.retention_days, settings.logging.sample_retention_hours
    ));

    out.push_str("## Incidents\n\n");
    if incidents.is_empty() {
        out.push_str("No incidents recorded.\n\n");
    }
    for inc in incidents.iter().rev() {
        let summary = inc.to_summary();
        out.push_str(&format!("### {} — {} ({})\n\n", summary.started_at, summary.classification_label, summary.status_label));
        out.push_str(&format!("ID: `{}`\n\n", summary.id));
        out.push_str(&format!("{}\n\n", summary.summary));
        for f in inc.factors.iter().filter(|f| f.role != "excluded") {
            out.push_str(&format!("- **{}** ({}, {:.0}%): {}\n", f.label, f.role, f.confidence * 100.0, f.description));
        }
        out.push('\n');
    }

    out.push_str("## Privacy\n\n");
    out.push_str("This report was generated locally by CamGuard. It contains device names, event messages and network quality metrics. It contains no camera images, no microphone audio, no meeting content, no credentials and no account information. No data was uploaded anywhere.\n");
    out
}

/// Pick a file name that does not overwrite an earlier export from the same second.
fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let path = Path::new(name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("export");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    for n in 1..1000 {
        let candidate = if ext.is_empty() {
            dir.join(format!("{stem}_{n}"))
        } else {
            dir.join(format!("{stem}_{n}.{ext}"))
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

fn ensure_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create export directory {}: {e}", dir.display()))
}

pub async fn export_data(
    db: &Db,
    export_dir: &str,
    format: &str,
    kind: &str,
    now: DateTime<Utc>,
) -> ExportResult {
    let dir = PathBuf::from(export_dir);
    if let Err(e) = ensure_dir(&dir) {
        return ExportResult { ok: false, path: None, count: 0, message: e };
    }
    let stamp = now_stamp(now);
    let pool = &db.pool;
    match format {
        "csv" => {
            if kind == "incidents" {
                let incidents = repo::all_incidents(pool, None).await;
                let mut csv = String::from("id,started_at,closed_at,classification,status,confidence,camera_name,evidence_count,acknowledged,summary\n");
                for inc in &incidents {
                    let s = inc.to_summary();
                    csv.push_str(&format!(
                        "{},{},{},{},{},{:.2},{},{},{},{}\n",
                        csv_escape(&s.id),
                        csv_escape(&s.started_at),
                        csv_escape(&s.closed_at.unwrap_or_default()),
                        csv_escape(&s.classification),
                        csv_escape(&s.status),
                        s.confidence,
                        csv_escape(&s.camera_name.unwrap_or_default()),
                        s.evidence_count,
                        if s.acknowledged { 1 } else { 0 },
                        csv_escape(&s.summary),
                    ));
                }
                let path = unique_path(&dir, &format!("camguard_incidents_{stamp}.csv"));
                match std::fs::write(&path, csv) {
                    Ok(_) => {
                        log_info!("export", "Exported {} incidents to {}", incidents.len(), path.display());
                        ExportResult { ok: true, path: Some(path.to_string_lossy().to_string()), count: incidents.len() as i64, message: format!("Exported {} incidents to CSV.", incidents.len()) }
                    }
                    Err(e) => ExportResult { ok: false, path: None, count: 0, message: format!("Could not write file: {e}") },
                }
            } else {
                let events = repo::all_events(pool, None).await;
                let mut csv = String::from("id,ts,category,severity,component,message,incident_id,recovery_status\n");
                for e in &events {
                    csv.push_str(&format!(
                        "{},{},{},{},{},{},{},{}\n",
                        csv_escape(&e.id),
                        csv_escape(&e.ts),
                        csv_escape(&e.category),
                        csv_escape(&e.severity),
                        csv_escape(&e.component),
                        csv_escape(&e.message),
                        csv_escape(e.incident_id.as_deref().unwrap_or("")),
                        csv_escape(e.recovery_status.as_deref().unwrap_or("")),
                    ));
                }
                let path = unique_path(&dir, &format!("camguard_events_{stamp}.csv"));
                match std::fs::write(&path, csv) {
                    Ok(_) => {
                        log_info!("export", "Exported {} events to {}", events.len(), path.display());
                        ExportResult { ok: true, path: Some(path.to_string_lossy().to_string()), count: events.len() as i64, message: format!("Exported {} events to CSV.", events.len()) }
                    }
                    Err(e) => ExportResult { ok: false, path: None, count: 0, message: format!("Could not write file: {e}") },
                }
            }
        }
        "json" => {
            let payload = if kind == "incidents" {
                let incidents = repo::all_incidents(pool, None).await;
                let items: Vec<serde_json::Value> = incidents
                    .iter()
                    .map(|inc| {
                        let s = inc.to_summary();
                        serde_json::json!({
                            "id": s.id, "startedAt": s.started_at, "closedAt": s.closed_at,
                            "classification": s.classification, "status": s.status, "confidence": s.confidence,
                            "cameraName": s.camera_name, "evidenceCount": s.evidence_count,
                            "acknowledged": s.acknowledged, "summary": s.summary, "factors": inc.factors,
                        })
                    })
                    .collect();
                serde_json::json!({
                    "exportedAt": repo::ts_to_str(now),
                    "app": "CamGuard",
                    "appVersion": env!("CARGO_PKG_VERSION"),
                    "kind": "incidents",
                    "count": items.len(),
                    "incidents": items,
                })
            } else {
                let events = repo::all_events(pool, None).await;
                serde_json::json!({
                    "exportedAt": repo::ts_to_str(now),
                    "app": "CamGuard",
                    "appVersion": env!("CARGO_PKG_VERSION"),
                    "kind": "events",
                    "count": events.len(),
                    "events": events,
                })
            };
            let count = payload.get("count").and_then(|c| c.as_i64()).unwrap_or(0);
            let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into());
            let path = unique_path(&dir, &format!("camguard_{kind}_{stamp}.json"));
            match std::fs::write(&path, text) {
                Ok(_) => {
                    log_info!("export", "Exported {count} {kind} to {}", path.display());
                    ExportResult { ok: true, path: Some(path.to_string_lossy().to_string()), count, message: format!("Exported {count} {kind} to JSON.") }
                }
                Err(e) => ExportResult { ok: false, path: None, count: 0, message: format!("Could not write file: {e}") },
            }
        }
        "report" => ExportResult { ok: false, path: None, count: 0, message: "Report export is handled by export_diagnostic_report.".into() },
        other => ExportResult { ok: false, path: None, count: 0, message: format!("Unsupported format: {other}") },
    }
}

pub async fn export_diagnostic_report(
    db: &Db,
    settings: &Settings,
    export_dir: &str,
    now: DateTime<Utc>,
) -> ExportResult {
    let dir = PathBuf::from(export_dir);
    if let Err(e) = ensure_dir(&dir) {
        return ExportResult { ok: false, path: None, count: 0, message: e };
    }
    let report = build_diagnostic_report(db, settings, env!("CARGO_PKG_VERSION"), now).await;
    let path = unique_path(&dir, &format!("camguard_diagnostic_report_{}.md", now_stamp(now)));
    match std::fs::write(&path, &report) {
        Ok(_) => {
            let path_str = path.to_string_lossy().to_string();
            repo::insert_diagnostic_report(&db.pool, now, "diagnostic_report", Some(&path_str), "Full diagnostic report").await;
            log_info!("export", "Diagnostic report written to {path_str}");
            ExportResult { ok: true, path: Some(path_str), count: 1, message: "Diagnostic report exported as Markdown.".into() }
        }
        Err(e) => ExportResult { ok: false, path: None, count: 0, message: format!("Could not write report: {e}") },
    }
}

pub async fn export_incident_report(
    db: &Db,
    export_dir: &str,
    incident_id: &str,
    now: DateTime<Utc>,
) -> ExportResult {
    let dir = PathBuf::from(export_dir);
    if let Err(e) = ensure_dir(&dir) {
        return ExportResult { ok: false, path: None, count: 0, message: e };
    }
    let detail = match incident_detail(db, incident_id).await {
        Some(d) => d,
        None => {
            return ExportResult { ok: false, path: None, count: 0, message: "Incident was not found.".into() }
        }
    };
    let short_id: String = incident_id.chars().take(8).collect();
    let path = unique_path(&dir, &format!("camguard_incident_{short_id}_{}.md", now_stamp(now)));
    match std::fs::write(&path, &detail.report_text) {
        Ok(_) => {
            let path_str = path.to_string_lossy().to_string();
            repo::insert_diagnostic_report(&db.pool, now, "incident_report", Some(&path_str), &format!("Incident {incident_id}")).await;
            log_info!("export", "Incident report written to {path_str}");
            ExportResult { ok: true, path: Some(path_str), count: 1, message: "Incident report exported as Markdown.".into() }
        }
        Err(e) => ExportResult { ok: false, path: None, count: 0, message: format!("Could not write report: {e}") },
    }
}
