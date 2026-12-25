//! 3-tier zero-config LAN discovery supporting multiple simultaneous Teachers.

use cm_core::config::StudentConfig;
use cm_core::get_broadcast_ipv4_addresses;
use cm_core::protocol::{decode_discovery_packet, encode_discovery_packet};
use cm_core::security::compute_discovery_tag;
use serde_json::json;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;

#[derive(Debug, Clone)]
pub struct DiscoveredEndpoint {
    pub host: String,
    pub port: u16,
    pub server_name: String,
    pub cert_fingerprint: String,
    pub source: String,
}

/// Broadcast a UDP `CLRMGR1` probe across all local subnet broadcasts and collect ALL matching teachers.
/// Deduplicates multi-NIC replies by TLS certificate fingerprint.
pub async fn discover_all_teachers_udp(
    classroom_id: &str,
    class_secret: &str,
    discovery_port: u16,
    timeout: Duration,
) -> Vec<DiscoveredEndpoint> {
    if classroom_id.trim().is_empty() || class_secret.trim().is_empty() {
        return Vec::new();
    }
    let tag = compute_discovery_tag(classroom_id, class_secret);
    let sock = match UdpSocket::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let _ = sock.set_broadcast(true);

    let probe = encode_discovery_packet(&json!({
        "type": "DISCOVER",
        "tag": tag,
        "client": cm_core::get_hostname(),
    }));

    for bcast in get_broadcast_ipv4_addresses() {
        let target = SocketAddr::from((bcast, discovery_port));
        let _ = sock.send_to(&probe, target).await;
    }

    let mut found = Vec::new();
    let mut seen_fp = HashSet::new();
    let mut seen_addr = HashSet::new();
    let mut buf = [0u8; 4096];
    let deadline = Instant::now() + timeout;

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match tokio::time::timeout(remaining, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, src))) => {
                let Some(pkt) = decode_discovery_packet(&buf[..n]) else {
                    continue;
                };
                if pkt.get("type").and_then(|v| v.as_str()) != Some("OFFER") {
                    continue;
                }
                if pkt.get("tag").and_then(|v| v.as_str()) != Some(tag.as_str()) {
                    continue;
                }
                let tcp_port = pkt.get("tcp_port").and_then(|v| v.as_u64()).unwrap_or(45455) as u16;
                let fp = pkt
                    .get("cert_fingerprint")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_uppercase();
                let name = pkt
                    .get("server_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let host = src.ip().to_string();
                if !fp.is_empty() && seen_fp.contains(&fp) {
                    continue;
                }
                if !seen_addr.insert((host.clone(), tcp_port)) {
                    continue;
                }
                if !fp.is_empty() {
                    seen_fp.insert(fp.clone());
                }
                found.push(DiscoveredEndpoint {
                    host,
                    port: tcp_port,
                    server_name: name,
                    cert_fingerprint: fp,
                    source: "udp_broadcast".to_string(),
                });
            }
            _ => break,
        }
    }
    found
}

/// Parse comma/semicolon-separated manual hosts (`ip`, `ip:port`, `host:port`).
pub fn parse_manual_hosts(manual_host: &str, default_port: u16) -> Vec<DiscoveredEndpoint> {
    let mut out = Vec::new();
    for raw in manual_host.split([',', ';', '\n']) {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let (host, port) = if let Some((h, p)) = token.rsplit_once(':') {
            if let Ok(parsed_port) = p.trim().parse::<u16>() {
                (h.trim().to_string(), parsed_port)
            } else {
                (token.to_string(), default_port)
            }
        } else {
            (token.to_string(), default_port)
        };
        if !host.is_empty() {
            out.push(DiscoveredEndpoint {
                host,
                port,
                server_name: String::new(),
                cert_fingerprint: String::new(),
                source: "manual".to_string(),
            });
        }
    }
    out
}

/// Resolve all candidate Teacher endpoints (Tier 1: UDP Broadcast, Tier 2: cached last server, Tier 3: manual).
pub async fn resolve_teacher_candidates(cfg: &StudentConfig) -> Vec<DiscoveredEndpoint> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();

    if cfg.discovery_enabled {
        let found = discover_all_teachers_udp(
            &cfg.classroom_id,
            &cfg.class_secret,
            cfg.discovery_port,
            Duration::from_millis(850),
        )
        .await;
        for ep in found {
            if seen.insert((ep.host.clone(), ep.port)) {
                result.push(ep);
            }
        }
    }

    for ep in parse_manual_hosts(&cfg.manual_host, cfg.manual_port) {
        if seen.insert((ep.host.clone(), ep.port)) {
            result.push(ep);
        }
    }

    if !cfg.last_server_host.trim().is_empty() {
        let key = (cfg.last_server_host.trim().to_string(), cfg.last_server_port);
        if seen.insert(key.clone()) {
            result.push(DiscoveredEndpoint {
                host: key.0,
                port: key.1,
                server_name: cfg.last_server_name.clone(),
                cert_fingerprint: String::new(),
                source: "last_known".to_string(),
            });
        }
    }
    result
}
