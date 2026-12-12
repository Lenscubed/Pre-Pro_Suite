//! Small networking helpers: invite links and this computer's address.

use std::net::{IpAddr, UdpSocket};

/// Splits an invite link like `https://sync.film.com/join/abc…` into the
/// server's address and the person's token. Accepts a bare token too, when
/// the server address is given separately.
pub fn parse_link(link: &str) -> Result<(String, String), String> {
    let link = link.trim();
    let bad =
        || "that doesn't look like an invite link; it should look like http://…/join/…".to_string();
    let rest = link
        .strip_prefix("http://")
        .map(|r| ("http://", r))
        .or_else(|| link.strip_prefix("https://").map(|r| ("https://", r)))
        .ok_or_else(bad)?;
    let (scheme, rest) = rest;
    let (host, path) = rest.split_once("/join/").ok_or_else(bad)?;
    let token: String = path
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if host.is_empty() || token.len() < 32 {
        return Err(bad());
    }
    Ok((format!("{scheme}{host}"), token))
}

/// The WebSocket address for a server's base URL.
pub fn socket_url(base: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    let ws = if let Some(r) = base.strip_prefix("https://") {
        format!("wss://{r}")
    } else if let Some(r) = base.strip_prefix("http://") {
        format!("ws://{r}")
    } else {
        format!("ws://{base}")
    };
    format!("{ws}/sync")
}

/// This computer's address on the local network, as other computers on the
/// same Wi-Fi would reach it. No traffic is sent: connecting a UDP socket
/// only asks the system which interface it would use.
pub fn lan_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:80").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then_some(ip)
}

/// This computer's Tailscale address (100.64.0.0/10), when Tailscale is
/// running: crew elsewhere reach the host there instead of on the Wi-Fi.
/// Asks the system which address it would use to reach Tailscale's own DNS
/// address, so it needs no Tailscale tools and works on every system.
pub fn tailscale_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("100.100.100.100:53").ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if is_tailscale(v4) => Some(IpAddr::V4(v4)),
        _ => None,
    }
}

fn is_tailscale(ip: std::net::Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_invite_links() {
        let t = "a".repeat(64);
        let (base, token) = parse_link(&format!(" https://sync.film.com/join/{t}\n")).unwrap();
        assert_eq!(base, "https://sync.film.com");
        assert_eq!(token, t);
        let (base, _) = parse_link(&format!("http://192.168.1.5:7878/join/{t}")).unwrap();
        assert_eq!(base, "http://192.168.1.5:7878");
        assert!(parse_link("hello").is_err());
        assert!(parse_link("http://x/join/short").is_err());
        assert_eq!(socket_url("https://a.b/"), "wss://a.b/sync");
        assert_eq!(socket_url("http://1.2.3.4:7878"), "ws://1.2.3.4:7878/sync");
    }

    #[test]
    fn tells_tailscale_addresses() {
        assert!(is_tailscale("100.101.5.9".parse().unwrap()));
        assert!(!is_tailscale("100.20.5.9".parse().unwrap()));
        assert!(!is_tailscale("192.168.1.5".parse().unwrap()));
    }
}
