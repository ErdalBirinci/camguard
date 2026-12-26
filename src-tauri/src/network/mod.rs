//! Network diagnostics: gateway reachability, internet reachability (ICMP), DNS, TCP and
//! HTTPS health checks. No continuous bandwidth testing is performed here.

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::models::{NetworkSample, NetworkThresholds, SpeedTestResult, Status};
use crate::settings::NetworkSettings;
use crate::windows::netinfo;

static ENDPOINT_ROTATION: AtomicUsize = AtomicUsize::new(0);

pub const CLOUDFLARE_ENDPOINT: &str = "https://cp.cloudflare.com/generate_204";
pub const GOOGLE_ENDPOINT: &str = "https://connectivitycheck.gstatic.com/generate_204";
pub const DNS_TARGET: &str = "cloudflare.com";

/// ICMP echo requests per internet target in one diagnostic cycle. Four probes per target
/// keep the effect of a single lost packet small and give the jitter estimate enough samples.
const PROBES_PER_TARGET: u32 = 4;

#[derive(Debug, Clone)]
pub struct NetAssessment {
    pub status: Status,
    pub label: String,
    pub diagnosis: String,
}

struct PingSummary {
    gateway_ok: bool,
    internet_up: bool,
    sent: u32,
    lost: u32,
    rtts: Vec<f64>,
    jitter_ms: Option<f64>,
}

fn ping_probe(gateway: Option<Ipv4Addr>, targets: Vec<Ipv4Addr>) -> PingSummary {
    let mut gateway_ok = false;
    if let Some(gw) = gateway {
        for _ in 0..2 {
            if netinfo::ping_ipv4(gw, 700).is_some() {
                gateway_ok = true;
                break;
            }
        }
    }
    let mut rtts: Vec<f64> = Vec::new();
    let mut jitters: Vec<f64> = Vec::new();
    let mut sent = 0u32;
    let mut lost = 0u32;
    for target in targets {
        let mut prev: Option<f64> = None;
        let mut diffs: Vec<f64> = Vec::new();
        for _ in 0..PROBES_PER_TARGET {
            sent += 1;
            match netinfo::ping_ipv4(target, 700) {
                Some(ms) => {
                    let ms = ms as f64;
                    rtts.push(ms);
                    if let Some(p) = prev {
                        diffs.push((ms - p).abs());
                    }
                    prev = Some(ms);
                }
                None => lost += 1,
            }
        }
        if !diffs.is_empty() {
            jitters.push(diffs.iter().sum::<f64>() / diffs.len() as f64);
        }
    }
    let jitter = if jitters.is_empty() {
        Some(0.0)
    } else {
        Some(jitters.iter().sum::<f64>() / jitters.len() as f64)
    };
    PingSummary {
        gateway_ok,
        internet_up: !rtts.is_empty(),
        sent,
        lost,
        rtts,
        jitter_ms: jitter,
    }
}

/// Host used for the DNS resolution check: the first enabled target.
pub fn dns_target_for(settings: &NetworkSettings) -> String {
    if settings.use_cloudflare {
        return DNS_TARGET.to_string();
    }
    if settings.use_google {
        return "dns.google".to_string();
    }
    if let Some(custom) = &settings.custom_https_url {
        if let Ok(url) = reqwest::Url::parse(custom) {
            if let Some(host) = url.host_str() {
                return host.to_string();
            }
        }
    }
    DNS_TARGET.to_string()
}

async fn dns_check(target: &str) -> (bool, Option<f64>) {
    let start = Instant::now();
    let ok = tokio::time::timeout(Duration::from_secs(2), tokio::net::lookup_host((target, 443)))
        .await
        .map(|r| r.map(|mut it| it.next().is_some()).unwrap_or(false))
        .unwrap_or(false);
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    (ok, if ok { Some(ms) } else { None })
}

async fn https_check(client: &reqwest::Client, endpoint: &str) -> (bool, Option<f64>, Option<f64>) {
    // TCP connect timing first, using the endpoint's own port.
    let url = reqwest::Url::parse(endpoint).ok();
    let mut tcp_ms = None;
    if let Some(host) = url.as_ref().and_then(|u| u.host_str()) {
        let port = url.as_ref().and_then(|u| u.port_or_known_default()).unwrap_or(443);
        let start = Instant::now();
        let addr = format!("{host}:{port}");
        if let Ok(Ok(_stream)) = tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(addr)).await {
            tcp_ms = Some(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let start = Instant::now();
    let ok = match client.get(endpoint).send().await {
        Ok(resp) => resp.status().is_success() || resp.status().is_redirection(),
        Err(_) => false,
    };
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    (ok, if ok { Some(ms) } else { None }, tcp_ms)
}

/// Run one full diagnostic cycle. Light traffic: 4-8 ICMP echo requests to internet targets
/// plus 1-2 gateway probes, one DNS lookup,
/// one TCP connection and one HTTPS GET returning an empty 204 response.
pub async fn run_network_check(client: &reqwest::Client, settings: &NetworkSettings) -> NetworkSample {
    let iface = tokio::task::spawn_blocking(netinfo::primary_interface)
        .await
        .ok()
        .flatten();
    let gateway_ip = iface
        .as_ref()
        .and_then(|i| i.gateway.as_deref())
        .and_then(|g| g.parse::<Ipv4Addr>().ok());
    let gateway_str = iface.as_ref().and_then(|i| i.gateway.clone());

    let mut ping_targets: Vec<Ipv4Addr> = Vec::new();
    if settings.use_cloudflare {
        ping_targets.push(Ipv4Addr::new(1, 1, 1, 1));
    }
    if settings.use_google {
        ping_targets.push(Ipv4Addr::new(8, 8, 8, 8));
    }
    if ping_targets.is_empty() {
        ping_targets.push(Ipv4Addr::new(1, 1, 1, 1));
    }

    let mut endpoints: Vec<String> = Vec::new();
    if settings.use_cloudflare {
        endpoints.push(CLOUDFLARE_ENDPOINT.to_string());
    }
    if settings.use_google {
        endpoints.push(GOOGLE_ENDPOINT.to_string());
    }
    if let Some(custom) = &settings.custom_https_url {
        endpoints.push(custom.clone());
    }
    let idx = ENDPOINT_ROTATION.fetch_add(1, Ordering::Relaxed);
    let endpoint = endpoints
        .get(idx % endpoints.len().max(1))
        .cloned()
        .unwrap_or_else(|| CLOUDFLARE_ENDPOINT.to_string());

    let dns_target = dns_target_for(settings);
    let dns_lookup = dns_target.clone();
    let ping_task = tokio::task::spawn_blocking(move || ping_probe(gateway_ip, ping_targets));
    let (dns_ok, dns_ms) = dns_check(&dns_lookup).await;
    let (https_ok, https_ms, tcp_ms) = https_check(client, &endpoint).await;
    let ping = ping_task.await.unwrap_or(PingSummary {
        gateway_ok: false,
        internet_up: false,
        sent: 0,
        lost: 0,
        rtts: Vec::new(),
        jitter_ms: None,
    });

    let icmp_blocked = ping.rtts.is_empty() && (https_ok || tcp_ms.is_some());
    let internet_ok = ping.internet_up || https_ok || tcp_ms.is_some();

    let latency = if ping.rtts.is_empty() {
        None
    } else {
        Some(ping.rtts.iter().sum::<f64>() / ping.rtts.len() as f64)
    };
    let latency_min = ping.rtts.iter().cloned().fold(None, |acc: Option<f64>, v| Some(acc.map_or(v, |a| a.min(v))));
    let latency_max = ping.rtts.iter().cloned().fold(None, |acc: Option<f64>, v| Some(acc.map_or(v, |a| a.max(v))));
    let loss_pct = if ping.sent == 0 {
        0.0
    } else {
        (ping.lost as f64 / ping.sent as f64) * 100.0
    };

    NetworkSample {
        interface_name: iface.as_ref().map(|i| i.name.clone()),
        interface_description: iface.as_ref().map(|i| i.description.clone()),
        interface_type: iface
            .as_ref()
            .map(|i| i.interface_type.clone())
            .unwrap_or_else(|| "none".into()),
        gateway: gateway_str,
        gateway_ok: ping.gateway_ok,
        internet_ok,
        dns_ok,
        https_ok,
        icmp_blocked,
        latency_ms: latency,
        latency_min_ms: latency_min,
        latency_max_ms: latency_max,
        jitter_ms: if ping.rtts.is_empty() { None } else { ping.jitter_ms },
        loss_pct,
        dns_ms,
        https_ms,
        tcp_ms,
        probes_sent: ping.sent,
        probes_lost: ping.lost,
        https_target: Some(endpoint),
        dns_target,
    }
}

/// Classify one sample against the configured thresholds.
pub fn classify(sample: &NetworkSample, t: &NetworkThresholds, outage_secs: f64) -> NetAssessment {
    let has_interface = sample.interface_name.is_some();
    if !has_interface || sample.gateway.is_none() {
        return NetAssessment {
            status: Status::Critical,
            label: "No network connection".into(),
            diagnosis: "No active network interface with a default gateway was found.".into(),
        };
    }
    if !sample.gateway_ok {
        return NetAssessment {
            status: Status::Critical,
            label: "Local network problem".into(),
            diagnosis: "The default gateway is not reachable. The problem is likely in the local network, Wi-Fi or router.".into(),
        };
    }
    if !sample.internet_ok {
        let crit = outage_secs >= t.outage_crit_seconds;
        let status = if crit { Status::Critical } else { Status::Warning };
        return NetAssessment {
            status,
            label: if crit { "Internet unavailable".into() } else { "Internet interruption".into() },
            diagnosis: format!(
                "Internet is unreachable while the gateway responds (outage {:.0} s). This points to a WAN or provider problem.",
                outage_secs.max(0.0)
            ),
        };
    }

    let mut crit: Vec<String> = Vec::new();
    let mut warn: Vec<String> = Vec::new();

    if let Some(latency) = sample.latency_ms {
        if latency >= t.latency_crit_ms {
            crit.push(format!("latency {:.0} ms", latency));
        } else if latency >= t.latency_warn_ms {
            warn.push(format!("latency {:.0} ms", latency));
        }
    }
    if let Some(jitter) = sample.jitter_ms {
        if jitter >= t.jitter_crit_ms {
            crit.push(format!("jitter {:.0} ms", jitter));
        } else if jitter >= t.jitter_warn_ms {
            warn.push(format!("jitter {:.0} ms", jitter));
        }
    }
    if sample.latency_ms.is_some() {
        if sample.loss_pct >= t.loss_crit_pct {
            crit.push(format!("packet loss {:.1}%", sample.loss_pct));
        } else if sample.loss_pct >= t.loss_warn_pct {
            warn.push(format!("packet loss {:.1}%", sample.loss_pct));
        }
    }
    if !sample.dns_ok {
        warn.push("DNS resolution failed".into());
    }
    if !sample.https_ok {
        warn.push("HTTPS health check failed".into());
    }

    if !crit.is_empty() {
        return NetAssessment {
            status: Status::Critical,
            label: "Network unstable".into(),
            diagnosis: format!("Critical network quality problem: {}.", crit.join(", ")),
        };
    }
    if !warn.is_empty() {
        return NetAssessment {
            status: Status::Warning,
            label: "Network degraded".into(),
            diagnosis: format!("Network quality warning: {}.", warn.join(", ")),
        };
    }
    let mut diagnosis = "Network is stable.".to_string();
    if sample.icmp_blocked {
        diagnosis = "Network is reachable. ICMP is blocked, so latency metrics are limited to TCP and HTTPS checks.".into();
    }
    NetAssessment {
        status: Status::Healthy,
        label: "Network stable".into(),
        diagnosis,
    }
}

/// Manual download speed test (never runs automatically). Uses Cloudflare's public download
/// endpoint for a 10 MB transfer.
pub async fn speed_test(client: &reqwest::Client) -> SpeedTestResult {
    let latency = tokio::task::spawn_blocking(|| netinfo::ping_ipv4(Ipv4Addr::new(1, 1, 1, 1), 1000))
        .await
        .ok()
        .flatten()
        .map(|v| v as f64);
    let url = "https://speed.cloudflare.com/__down?bytes=10000000";
    let start = Instant::now();
    let result = async {
        let mut resp = client.get(url).send().await.map_err(|e| format!("Request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Endpoint returned status {}", resp.status().as_u16()));
        }
        let mut bytes: u64 = 0;
        while let Some(chunk) = resp.chunk().await.map_err(|e| format!("Transfer interrupted: {e}"))? {
            bytes += chunk.len() as u64;
            if start.elapsed() > Duration::from_secs(20) {
                break;
            }
        }
        Ok(bytes)
    }
    .await;
    let duration = start.elapsed();
    match result {
        Ok(bytes) if bytes > 0 && duration.as_secs_f64() > 0.05 => {
            let mbps = (bytes as f64 * 8.0) / duration.as_secs_f64() / 1_000_000.0;
            SpeedTestResult {
                ok: true,
                download_mbps: Some((mbps * 10.0).round() / 10.0),
                latency_ms: latency,
                bytes: Some(bytes),
                duration_ms: Some(duration.as_millis() as u64),
                message: format!("Download speed test finished: {:.1} Mbps", mbps),
            }
        }
        Ok(bytes) => SpeedTestResult {
            ok: false,
            download_mbps: None,
            latency_ms: latency,
            bytes: Some(bytes),
            duration_ms: Some(duration.as_millis() as u64),
            message: "Speed test returned too little data to measure.".into(),
        },
        Err(e) => SpeedTestResult {
            ok: false,
            download_mbps: None,
            latency_ms: latency,
            bytes: None,
            duration_ms: None,
            message: e,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_sample() -> NetworkSample {
        NetworkSample {
            interface_name: Some("Wi-Fi".into()),
            gateway: Some("192.168.1.1".into()),
            interface_type: "wifi".into(),
            gateway_ok: true,
            internet_ok: true,
            dns_ok: true,
            https_ok: true,
            latency_ms: Some(25.0),
            jitter_ms: Some(4.0),
            loss_pct: 0.0,
            ..Default::default()
        }
    }

    #[test]
    fn healthy_network_is_healthy() {
        let a = classify(&base_sample(), &NetworkThresholds::default(), 0.0);
        assert_eq!(a.status, Status::Healthy);
    }

    #[test]
    fn warning_thresholds_trigger_warning() {
        let mut s = base_sample();
        s.latency_ms = Some(150.0);
        s.loss_pct = 3.0;
        let a = classify(&s, &NetworkThresholds::default(), 0.0);
        assert_eq!(a.status, Status::Warning);
        assert!(a.diagnosis.contains("latency"));
        assert!(a.diagnosis.contains("packet loss"));
    }

    #[test]
    fn critical_thresholds_trigger_critical() {
        let mut s = base_sample();
        s.jitter_ms = Some(75.0);
        let a = classify(&s, &NetworkThresholds::default(), 0.0);
        assert_eq!(a.status, Status::Critical);
    }

    #[test]
    fn gateway_failure_is_local_problem() {
        let mut s = base_sample();
        s.gateway_ok = false;
        s.internet_ok = false;
        let a = classify(&s, &NetworkThresholds::default(), 20.0);
        assert_eq!(a.status, Status::Critical);
        assert!(a.diagnosis.contains("gateway"));
    }

    #[test]
    fn internet_outage_escalates_with_duration() {
        let mut s = base_sample();
        s.internet_ok = false;
        let warn = classify(&s, &NetworkThresholds::default(), 4.0);
        assert_eq!(warn.status, Status::Warning);
        let crit = classify(&s, &NetworkThresholds::default(), 12.0);
        assert_eq!(crit.status, Status::Critical);
        assert!(crit.diagnosis.contains("WAN"));
    }

    #[test]
    fn icmp_blocked_is_not_reported_as_unstable() {
        let mut s = base_sample();
        s.icmp_blocked = true;
        s.latency_ms = None;
        s.jitter_ms = None;
        s.loss_pct = 100.0;
        let a = classify(&s, &NetworkThresholds::default(), 0.0);
        assert_eq!(a.status, Status::Healthy);
    }
}
