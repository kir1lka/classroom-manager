//! Shared core library for Classroom Manager v4.0 (Rust + WebView2).

pub mod capture;
pub mod config;
pub mod protocol;
pub mod security;
pub mod updater;
pub mod version;
pub mod win_dpi;

/// Resolve local IPv4 addresses on LAN interfaces (excluding loopback 127.x and APIPA 169.254.x).
pub fn get_local_ipv4_addresses() -> Vec<String> {
    let mut ips = Vec::new();
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if let if_addrs::IfAddr::V4(v4) = iface.addr {
                let ip = v4.ip;
                if !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() {
                    let s = ip.to_string();
                    if !ips.contains(&s) {
                        ips.push(s);
                    }
                }
            }
        }
    }
    if ips.is_empty() {
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if sock.connect("8.8.8.8:80").is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    if let std::net::IpAddr::V4(v4) = addr.ip() {
                        if !v4.is_loopback() && !v4.is_unspecified() {
                            ips.push(v4.to_string());
                        }
                    }
                }
            }
        }
    }
    if ips.is_empty() {
        ips.push("127.0.0.1".to_string());
    }
    ips
}

/// Return all subnet broadcast IPv4 targets plus `255.255.255.255` for reliable multi-NIC UDP discovery.
pub fn get_broadcast_ipv4_addresses() -> Vec<std::net::Ipv4Addr> {
    use std::net::Ipv4Addr;
    let mut targets = vec![Ipv4Addr::BROADCAST];
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if let if_addrs::IfAddr::V4(v4) = iface.addr {
                if v4.ip.is_loopback() || v4.ip.is_unspecified() {
                    continue;
                }
                if let Some(bcast) = v4.broadcast {
                    if !targets.contains(&bcast) {
                        targets.push(bcast);
                    }
                } else {
                    let ip_u = u32::from(v4.ip);
                    let mask_u = u32::from(v4.netmask);
                    let calc = Ipv4Addr::from(ip_u | !mask_u);
                    if !targets.contains(&calc) {
                        targets.push(calc);
                    }
                }
            }
        }
    }
    targets
}

/// Get Windows/host machine name.
pub fn get_hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "PC".to_string())
}

/// Get active OS user name.
pub fn get_username() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "User".to_string())
}

/// Format OS description string.
pub fn get_os_info() -> String {
    if cfg!(windows) {
        "Windows 10/11".to_string()
    } else {
        std::env::consts::OS.to_string()
    }
}
