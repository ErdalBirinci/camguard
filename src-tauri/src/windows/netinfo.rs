//! Network interface discovery and ICMP echo through the Windows IP Helper API.

use std::ffi::c_void;
use std::net::{Ipv4Addr, Ipv6Addr};

use ::windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
use ::windows::Win32::NetworkManagement::IpHelper::*;
use ::windows::Win32::Networking::WinSock::{SOCKADDR, SOCKADDR_IN};

const AF_INET: u32 = 2;
const GAA_FLAG_INCLUDE_GATEWAYS: u32 = 0x0080;
const IF_TYPE_ETHERNET: u32 = 6;
const IF_TYPE_PPP: u32 = 23;
const IF_TYPE_LOOPBACK: u32 = 24;
const IF_TYPE_IEEE80211: u32 = 71;
const IF_TYPE_TUNNEL: u32 = 131;
const IF_TYPE_WWANPP: u32 = 243;

#[derive(Debug, Clone)]
pub struct InterfaceInfo {
    pub name: String,
    pub description: String,
    pub ipv4: Option<String>,
    pub gateway: Option<String>,
    pub interface_type: String,
    pub is_up: bool,
}

fn pwstr_to_string(ptr: ::windows::core::PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { ptr.to_string().unwrap_or_default() }
}

fn sockaddr_to_ip(addr: &SOCKADDR) -> Option<String> {
    unsafe {
        if addr.sa_family.0 as u32 == AF_INET {
            let sin = &*(addr as *const SOCKADDR as *const SOCKADDR_IN);
            let bytes = sin.sin_addr.S_un.S_addr.to_ne_bytes();
            return Some(Ipv4Addr::from(bytes).to_string());
        }
        let raw = &*(addr as *const SOCKADDR as *const ::windows::Win32::Networking::WinSock::SOCKADDR_IN6);
        let bytes = raw.sin6_addr.u.Byte;
        Some(Ipv6Addr::from(bytes).to_string())
    }
}

fn if_type_name(if_type: u32) -> &'static str {
    match if_type {
        IF_TYPE_ETHERNET => "ethernet",
        IF_TYPE_IEEE80211 => "wifi",
        IF_TYPE_PPP => "ppp",
        IF_TYPE_WWANPP => "mobile",
        IF_TYPE_TUNNEL => "tunnel",
        IF_TYPE_LOOPBACK => "loopback",
        _ => "other",
    }
}

/// Find the primary active network interface (up, with a default gateway).
pub fn primary_interface() -> Option<InterfaceInfo> {
    unsafe {
        let mut size = 0u32;
        let mut buf: Vec<u8> = Vec::new();
        let mut ok = false;
        for _ in 0..4 {
            let ret = GetAdaptersAddresses(
                AF_INET,
                GET_ADAPTERS_ADDRESSES_FLAGS(GAA_FLAG_INCLUDE_GATEWAYS),
                None,
                if buf.is_empty() {
                    None
                } else {
                    Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH)
                },
                &mut size,
            );
            if ret == 0 {
                ok = true;
                break;
            }
            if ret == ERROR_BUFFER_OVERFLOW.0 && size > 0 {
                buf = vec![0u8; size as usize];
                continue;
            }
            break;
        }
        if !ok || buf.is_empty() {
            return None;
        }

        let mut best: Option<(i32, InterfaceInfo)> = None;
        let mut ptr = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !ptr.is_null() {
            let a = &*ptr;
            ptr = a.Next;
            let if_type = a.IfType;
            if if_type == IF_TYPE_LOOPBACK || if_type == IF_TYPE_TUNNEL {
                continue;
            }
            let name = pwstr_to_string(a.FriendlyName);
            let description = pwstr_to_string(a.Description);
            let is_up = a.OperStatus.0 == 1; // IfOperStatusUp
            let mut ipv4 = None;
            let mut uni = a.FirstUnicastAddress;
            while !uni.is_null() {
                let u = &*uni;
                if u.Address.lpSockaddr.is_null() {
                    uni = u.Next;
                    continue;
                }
                if let Some(ip) = sockaddr_to_ip(&*u.Address.lpSockaddr) {
                    if !ip.contains(':') && ip != "127.0.0.1" {
                        ipv4 = Some(ip);
                        break;
                    }
                }
                uni = u.Next;
            }
            let mut gateway = None;
            let mut gw = a.FirstGatewayAddress;
            while !gw.is_null() {
                let g = &*gw;
                if g.Address.lpSockaddr.is_null() {
                    gw = g.Next;
                    continue;
                }
                if let Some(ip) = sockaddr_to_ip(&*g.Address.lpSockaddr) {
                    if !ip.contains(':') {
                        gateway = Some(ip);
                        break;
                    }
                }
                gw = g.Next;
            }
            let mut score = 0;
            if is_up {
                score += 10;
            }
            if gateway.is_some() {
                score += 20;
            }
            if ipv4.is_some() {
                score += 5;
            }
            if if_type == IF_TYPE_ETHERNET {
                score += 2;
            }
            let info = InterfaceInfo {
                name,
                description,
                ipv4,
                gateway,
                interface_type: if_type_name(if_type).to_string(),
                is_up,
            };
            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((score, info));
            }
        }
        best.map(|(_, i)| i)
    }
}

/// Send one ICMP echo request. Returns round trip time in milliseconds.
pub fn ping_ipv4(ip: Ipv4Addr, timeout_ms: u32) -> Option<u32> {
    unsafe {
        let handle = IcmpCreateFile().ok()?;
        let addr = u32::from_ne_bytes(ip.octets());
        let payload = *b"CamGuard";
        let mut reply: Vec<u8> = vec![0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + 128];
        let count = IcmpSendEcho(
            handle,
            addr,
            payload.as_ptr() as *const c_void,
            payload.len() as u16,
            None,
            reply.as_mut_ptr() as *mut c_void,
            reply.len() as u32,
            timeout_ms,
        );
        let result = if count > 0 {
            let r = &*(reply.as_ptr() as *const ICMP_ECHO_REPLY);
            if r.Status == 0 {
                Some(r.RoundTripTime)
            } else {
                None
            }
        } else {
            None
        };
        let _ = IcmpCloseHandle(handle);
        result
    }
}

/// Convert a string (IPv4 address or hostname) to an IPv4 address. Hostnames are resolved
/// through the system resolver.
pub fn resolve_ipv4(host: &str) -> Option<Ipv4Addr> {
    use std::net::ToSocketAddrs;
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Some(ip);
    }
    (host, 0u16)
        .to_socket_addrs()
        .ok()?
        .find_map(|a| match a.ip() {
            std::net::IpAddr::V4(v4) => Some(v4),
            _ => None,
        })
}
