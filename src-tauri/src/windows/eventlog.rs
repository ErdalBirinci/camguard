//! Windows Event Log reader (Kernel-PnP device events).
//!
//! Queries the Kernel-PnP configuration channel for:
//!   410 — device started
//!   411 — device had a problem starting
//!   420 — device was deleted
//! If the channel is not available on the system, an empty list is returned.

use chrono::{DateTime, Utc};
use ::windows::Win32::System::EventLog::*;

use crate::models::OsEventInfo;

const CHANNELS: [&str; 2] = [
    "Microsoft-Windows-Kernel-PnP/Configuration",
    "Microsoft-Windows-Kernel-PnP/Device Configuration",
];

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn xml_tag_value(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let after = &xml[start + open.len()..];
    let gt = after.find('>')?;
    let value_start = start + open.len() + gt + 1;
    let close = format!("</{tag}>");
    let end = xml[value_start..].find(&close)?;
    Some(xml[value_start..value_start + end].to_string())
}

fn xml_attr(xml: &str, needle: &str, attr: &str) -> Option<String> {
    let pos = xml.find(needle)?;
    let slice = &xml[pos..];
    let apos = slice.find(attr)?;
    let rest = &slice[apos + attr.len()..];
    let quote = rest.chars().find(|c| *c == '\'' || *c == '"')?;
    let rest = rest.split_once(quote)?.1;
    let end = rest.find(quote)?;
    Some(rest[..end].to_string())
}

fn xml_data_value(xml: &str, name: &str) -> Option<String> {
    // <Data Name='DeviceInstanceId'>value</Data>
    let needle = format!("Name='{name}'");
    let pos = xml.find(&needle).or_else(|| xml.find(&format!("Name=\"{name}\"")))?;
    let rest = &xml[pos..];
    let gt = rest.find('>')?;
    let value_start = pos + gt + 1;
    let end = xml[value_start..].find("</Data>")?;
    Some(xml[value_start..value_start + end].to_string())
}

fn parse_event_xml(xml: &str) -> Option<OsEventInfo> {
    let event_id: u32 = xml_tag_value(xml, "EventID")?.trim().parse().ok()?;
    let provider = xml_attr(xml, "<Provider", "Name").unwrap_or_default();
    let time_raw = xml_attr(xml, "<TimeCreated", "SystemTime")?;
    // An event without a parseable timestamp cannot be placed on the timeline: skip it
    // instead of pretending it happened now.
    let ts = DateTime::parse_from_rfc3339(&time_raw).ok()?.with_timezone(&Utc);
    let level = xml_tag_value(xml, "Level").unwrap_or_else(|| "0".into());
    let device = xml_data_value(xml, "DeviceInstanceId")
        .or_else(|| xml_data_value(xml, "DeviceInstanceID"));
    let kind = match event_id {
        420 => "removed",
        411 => "problem",
        410 => "started",
        _ => "other",
    };
    let message = match event_id {
        420 => format!("Windows Kernel-PnP: device deleted ({})", device.clone().unwrap_or_default()),
        411 => format!(
            "Windows Kernel-PnP: device had a problem starting ({})",
            device.clone().unwrap_or_default()
        ),
        410 => format!("Windows Kernel-PnP: device started ({})", device.clone().unwrap_or_default()),
        _ => format!("Windows Kernel-PnP event {event_id}"),
    };
    Some(OsEventInfo {
        event_id,
        provider,
        level,
        message,
        device_instance_id: device,
        ts: ts.to_rfc3339(),
        kind: kind.to_string(),
    })
}

/// Read recent Kernel-PnP device events that happened at or after `since`.
pub fn query_pnp_events(since: DateTime<Utc>) -> Vec<OsEventInfo> {
    unsafe {
        for channel in CHANNELS {
            let channel_w = wide(channel);
            let query = wide("*[System[(EventID=420 or EventID=410 or EventID=411)]]");
            let handle = match EvtQuery(
                None,
                ::windows::core::PCWSTR(channel_w.as_ptr()),
                ::windows::core::PCWSTR(query.as_ptr()),
                EvtQueryChannelPath.0 | EvtQueryReverseDirection.0,
            ) {
                Ok(h) => h,
                Err(_) => continue,
            };
            let mut out = Vec::new();
            let mut handles = [0isize; 16];
            'outer: loop {
                let mut returned = 0u32;
                let capacity = handles.len() as u32;
                if EvtNext(handle, &mut handles, capacity, 0, &mut returned as *mut u32).is_err()
                {
                    break;
                }
                let batch = &handles[..returned as usize];
                for (idx, &raw) in batch.iter().enumerate() {
                    let evt = ::windows::Win32::System::EventLog::EVT_HANDLE(raw);
                    let mut used = 0u32;
                    let mut props = 0u32;
                    let first = EvtRender(None, evt, EvtRenderEventXml.0, 0, None, &mut used, &mut props);
                    if first.is_ok() || used == 0 {
                        let _ = EvtClose(evt);
                        for &rest in &batch[idx + 1..] {
                            let _ = EvtClose(::windows::Win32::System::EventLog::EVT_HANDLE(rest));
                        }
                        break 'outer;
                    }
                    let mut buf: Vec<u16> = vec![0u16; (used as usize / 2) + 2];
                    let ok = EvtRender(
                        None,
                        evt,
                        EvtRenderEventXml.0,
                        (buf.len() * 2) as u32,
                        Some(buf.as_mut_ptr() as *mut _),
                        &mut used,
                        &mut props,
                    )
                    .is_ok();
                    let mut reached_since = false;
                    if ok {
                        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                        let xml = String::from_utf16_lossy(&buf[..end]);
                        if let Some(info) = parse_event_xml(&xml) {
                            if let Ok(ts) = DateTime::parse_from_rfc3339(&info.ts) {
                                if ts.with_timezone(&Utc) < since {
                                    reached_since = true;
                                } else {
                                    out.push(info);
                                }
                            }
                        }
                    }
                    let _ = EvtClose(evt);
                    if reached_since {
                        // Events arrive newest first: close the rest of the batch and stop.
                        for &rest in &batch[idx + 1..] {
                            let _ = EvtClose(::windows::Win32::System::EventLog::EVT_HANDLE(rest));
                        }
                        break 'outer;
                    }
                }
            }
            let _ = EvtClose(handle);
            if !out.is_empty() || channel == CHANNELS[0] {
                return out;
            }
        }
        Vec::new()
    }
}
