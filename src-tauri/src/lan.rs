//! Same-Wi-Fi joining: a computer that hosts a production announces it on
//! the local network (mDNS, like printers do), other computers list what
//! they find, and someone can ask to join by name. The producer lets them
//! in from their app, and the answer carries an ordinary invite link.

use std::net::IpAddr;
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::Serialize;
use tauri::State;

use crate::{AppState, CmdResult};

const SERVICE: &str = "_preprosuite._tcp.local.";

/// The announcement, while this computer hosts. Dropping it stops it.
pub(crate) struct Advert(ServiceDaemon);

impl Drop for Advert {
    fn drop(&mut self) {
        let _ = self.0.shutdown();
    }
}

/// Announces a hosted production on the local network.
pub(crate) fn announce(ip: IpAddr, port: u16, id: &str, title: &str) -> Result<Advert, String> {
    let daemon = ServiceDaemon::new().map_err(|e| e.to_string())?;
    // Instance names are capped at 63 bytes; the id keeps them unique.
    let short: String = title.chars().take(40).collect();
    let instance = format!("{short} {}", &id[..8.min(id.len())]);
    let host = format!("prepro-{}.local.", &id[..8.min(id.len())]);
    let title_txt: String = title.chars().take(120).collect();
    let props = [("id", id), ("title", title_txt.as_str())];
    let info = ServiceInfo::new(SERVICE, &instance, &host, ip, port, &props[..])
        .map_err(|e| e.to_string())?;
    daemon.register(info).map_err(|e| e.to_string())?;
    Ok(Advert(daemon))
}

/// A production someone hosts on this network.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct LanProduction {
    pub id: String,
    pub title: String,
    /// Its sync server, e.g. `http://192.168.1.20:7878`.
    pub url: String,
}

/// Listens for a couple of seconds and lists what's announced.
#[tauri::command]
pub(crate) async fn lan_productions() -> CmdResult<Vec<LanProduction>> {
    tauri::async_runtime::spawn_blocking(|| {
        let daemon = ServiceDaemon::new().map_err(|e| e.to_string())?;
        let rx = daemon.browse(SERVICE).map_err(|e| e.to_string())?;
        let until = Instant::now() + Duration::from_millis(2500);
        let mut found: Vec<LanProduction> = Vec::new();
        while let Ok(event) = rx.recv_deadline(until) {
            if let ServiceEvent::ServiceResolved(s) = event {
                let (Some(id), Some(ip)) = (
                    s.get_property_val_str("id"),
                    s.get_addresses_v4().into_iter().next(),
                ) else {
                    continue;
                };
                let p = LanProduction {
                    id: id.to_owned(),
                    title: s
                        .get_property_val_str("title")
                        .unwrap_or("Production")
                        .to_owned(),
                    url: format!("http://{ip}:{}", s.get_port()),
                };
                if !found.iter().any(|f| f.id == p.id) {
                    found.push(p);
                }
            }
        }
        let _ = daemon.shutdown();
        found.sort_by(|a, b| a.title.cmp(&b.title));
        Ok(found)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn client() -> CmdResult<reqwest::Client> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        // Straight to the computer next door, never through a proxy.
        .no_proxy()
        .build()
        .map_err(|e| e.to_string())
}

/// Only addresses on this network: a found production, never a typed URL.
fn local_url(url: &str) -> CmdResult<String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("not a computer on this network")?;
    let host = rest.split(['/', ':']).next().unwrap_or("");
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) if ip.is_private() || ip.is_loopback() || ip.is_link_local() => {
            Ok(url.trim_end_matches('/').to_owned())
        }
        _ => Err("not a computer on this network".into()),
    }
}

async fn answer_text(r: reqwest::Response) -> CmdResult<String> {
    let ok = r.status().is_success();
    let text = r.text().await.map_err(|e| e.to_string())?;
    if ok { Ok(text) } else { Err(text) }
}

/// Asks to join a production found on this network. Returns the request's id.
#[tauri::command]
pub(crate) async fn lan_knock(url: String, project: String, name: String) -> CmdResult<String> {
    let url = local_url(&url)?;
    let body = serde_json::json!({ "project": project, "name": name }).to_string();
    let r = client()?
        .post(format!("{url}/knock"))
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|_| "couldn't reach that computer; is it still on this Wi-Fi?".to_string())?;
    let text = answer_text(r).await?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    v["id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "the host didn't answer properly".into())
}

/// Whether the producer answered: "waiting", "in" (with an invite link), or "out".
#[derive(Debug, Clone, Serialize)]
pub(crate) struct KnockAnswer {
    pub state: String,
    pub link: Option<String>,
}

#[tauri::command]
pub(crate) async fn lan_knock_status(url: String, id: String) -> CmdResult<KnockAnswer> {
    let url = local_url(&url)?;
    let r = client()?
        .get(format!("{url}/knock/{id}"))
        .send()
        .await
        .map_err(|_| "lost touch with that computer".to_string())?;
    let text = answer_text(r).await?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(KnockAnswer {
        state: v["state"].as_str().unwrap_or("out").to_owned(),
        link: v["link"].as_str().map(str::to_owned),
    })
}

/// The producer lets someone in with a job, or turns them away.
#[tauri::command]
pub(crate) fn answer_knock(
    state: State<AppState>,
    knock: String,
    role: Option<String>,
    person: Option<String>,
) -> CmdResult<()> {
    let knock = knock.parse().map_err(|_| "not a request id")?;
    state
        .remote
        .send_msg(prepro_sync::protocol::ClientMsg::Answer {
            knock,
            role,
            person,
        })
}

/// Names on the team that haven't joined yet, to pick from when asking.
#[tauri::command]
pub(crate) async fn lan_names(url: String, project: String) -> CmdResult<Vec<String>> {
    let url = local_url(&url)?;
    let r = client()?
        .get(format!("{url}/knock/names/{project}"))
        .send()
        .await
        .map_err(|_| "couldn't reach that computer".to_string())?;
    let text = answer_text(r).await?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(v["names"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| n.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_addresses() {
        assert!(local_url("http://192.168.1.20:7878").is_ok());
        assert!(local_url("http://10.0.0.5:7878/").is_ok());
        assert!(local_url("https://192.168.1.20:7878").is_err());
        assert!(local_url("http://8.8.8.8:7878").is_err());
        assert!(local_url("http://example.com").is_err());
    }
}
