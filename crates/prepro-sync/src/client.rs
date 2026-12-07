//! The app's side of server sync. Runs on a background task, reconnects by
//! itself after the network drops, and catches up from state vectors, so
//! edits made offline go up as soon as the server is back.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use prepro_core::{Access, Applied, Manifest, Uuid, Workspace};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message;

use crate::net::socket_url;
use crate::protocol::{self, ClientMsg, Member, PROTOCOL, Present, ServerMsg};

/// Where to connect and as whom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    /// The server's base address, e.g. `http://192.168.1.20:7878`.
    pub url: String,
    pub token: String,
    pub device: Uuid,
}

/// What the client tells the app.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    Connected {
        name: String,
        access: Access,
        server: String,
    },
    /// Changes from others were applied to the workspace.
    Applied(Applied),
    Access(Access),
    Presence(Vec<Present>),
    /// Someone's cursor in a document: a Yjs awareness update, base64.
    Cursor {
        doc: Uuid,
        data: String,
    },
    Members(Vec<Member>),
    /// People on the same network waiting to be let in (producers only).
    Knocks(Vec<crate::protocol::KnockView>),
    /// The email account alerts go out from (producer only).
    Mail(Option<crate::alerts::MailView>),
    /// How a test email went.
    MailSent {
        ok: bool,
        message: String,
    },
    /// A change was refused; the local copy was replaced with the server's.
    Denied(String),
    /// A problem worth showing; the client keeps trying.
    Error(String),
    /// The link no longer works; the client has stopped.
    Rejected(String),
    Disconnected,
}

/// The app's side: access to the open workspace and somewhere to report.
pub trait Host: Send + Sync + 'static {
    fn with_ws<R>(&self, f: impl FnOnce(&mut Workspace) -> R) -> Option<R>;
    fn event(&self, e: ClientEvent);
}

/// Controls a running connection. Dropping it stops the client.
pub struct ClientHandle {
    tx: mpsc::UnboundedSender<ClientMsg>,
    _stop: watch::Sender<bool>,
}

impl ClientHandle {
    /// Sends a message (presence, crew list changes). Dropped while offline.
    pub fn send(&self, msg: ClientMsg) {
        let _ = self.tx.send(msg);
    }
}

/// TLS for `https://` servers uses the `ring` crypto provider. The newer
/// default (aws-lc-rs) bundles code under the OpenSSL license, which the
/// project's license rules don't allow.
#[allow(deprecated)]
pub(crate) fn tls() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Starts syncing in the background on `rt`.
pub fn connect<H: Host>(
    rt: &tokio::runtime::Handle,
    conn: Connection,
    host: Arc<H>,
) -> ClientHandle {
    tls();
    let (tx, rx) = mpsc::unbounded_channel();
    let (stop_tx, stop_rx) = watch::channel(false);
    rt.spawn(run(conn, host, rx, stop_rx));
    ClientHandle { tx, _stop: stop_tx }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn open(url: &str) -> Result<Socket, String> {
    tls();
    let fut = tokio_tungstenite::connect_async(socket_url(url));
    match tokio::time::timeout(Duration::from_secs(10), fut).await {
        Ok(Ok((s, _))) => Ok(s),
        Ok(Err(e)) => Err(format!("can't reach the sync server at {url} ({e})")),
        Err(_) => Err(format!("the sync server at {url} didn't answer")),
    }
}

async fn send(s: &mut Socket, msg: &ClientMsg) -> Result<(), String> {
    let text = serde_json::to_string(msg).map_err(|e| e.to_string())?;
    s.send(Message::Text(text.into()))
        .await
        .map_err(|e| e.to_string())
}

async fn next_msg(s: &mut Socket) -> Option<ServerMsg> {
    loop {
        match s.next().await? {
            Ok(Message::Text(t)) => match serde_json::from_str(&t) {
                Ok(m) => return Some(m),
                Err(_) => continue,
            },
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => continue,
        }
    }
}

/// Signs in once and returns the server's welcome, without syncing. Used
/// to look at an invite link before making a local copy of the project.
pub async fn peek(url: &str, token: &str) -> Result<(Manifest, String, Access, String), String> {
    let mut s = open(url).await?;
    send(
        &mut s,
        &ClientMsg::Hello {
            token: token.to_owned(),
            device: Uuid::nil(),
            protocol: PROTOCOL,
        },
    )
    .await?;
    let reply = tokio::time::timeout(Duration::from_secs(15), next_msg(&mut s)).await;
    let _ = s.close(None).await;
    match reply {
        Ok(Some(ServerMsg::Welcome {
            manifest,
            name,
            access,
            server,
            ..
        })) => Ok((manifest, name, access, server)),
        Ok(Some(ServerMsg::Error { reason, .. })) => Err(reason),
        _ => Err("the sync server didn't answer properly".into()),
    }
}

/// Puts a project on a server for the first time. Returns the producer's
/// token and invite link.
pub async fn create_on_server(
    url: &str,
    setup_code: &str,
    owner_name: &str,
    owner_email: &str,
    manifest: &Manifest,
) -> Result<(String, String), String> {
    let mut s = open(url).await?;
    send(
        &mut s,
        &ClientMsg::CreateProject {
            setup_code: setup_code.to_owned(),
            owner_name: owner_name.to_owned(),
            owner_email: owner_email.to_owned(),
            manifest: manifest.clone(),
        },
    )
    .await?;
    let reply = tokio::time::timeout(Duration::from_secs(15), next_msg(&mut s)).await;
    let _ = s.close(None).await;
    match reply {
        Ok(Some(ServerMsg::Created { token, link })) => Ok((token, link)),
        Ok(Some(ServerMsg::Error { reason, .. })) => Err(reason),
        _ => Err("the sync server didn't answer properly".into()),
    }
}

enum End {
    Stop,
    Retry(String),
    Rejected(String),
}

async fn run<H: Host>(
    conn: Connection,
    host: Arc<H>,
    mut rx: mpsc::UnboundedReceiver<ClientMsg>,
    mut stop: watch::Receiver<bool>,
) {
    let mut wait = Duration::from_secs(1);
    loop {
        let started = std::time::Instant::now();
        let end = tokio::select! {
            e = session(&conn, &*host, &mut rx) => e,
            _ = stop.changed() => End::Stop,
        };
        match end {
            End::Stop => return,
            End::Rejected(reason) => {
                host.event(ClientEvent::Rejected(reason));
                return;
            }
            End::Retry(reason) => {
                host.event(ClientEvent::Error(reason));
                host.event(ClientEvent::Disconnected);
            }
        }
        if started.elapsed() > Duration::from_secs(30) {
            wait = Duration::from_secs(1);
        }
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = stop.changed() => return,
        }
        wait = (wait * 2).min(Duration::from_secs(30));
    }
}

fn svs(ws: &Workspace) -> BTreeMap<Uuid, String> {
    ws.synced_docs()
        .into_iter()
        .filter_map(|d| Some((d, protocol::encode(&ws.state_vector(d).ok()?))))
        .collect()
}

async fn session<H: Host>(
    conn: &Connection,
    host: &H,
    rx: &mut mpsc::UnboundedReceiver<ClientMsg>,
) -> End {
    let mut s = match open(&conn.url).await {
        Ok(s) => s,
        Err(e) => return End::Retry(e),
    };
    let hello = ClientMsg::Hello {
        token: conn.token.clone(),
        device: conn.device,
        protocol: PROTOCOL,
    };
    if let Err(e) = send(&mut s, &hello).await {
        return End::Retry(e);
    }
    let welcome = match tokio::time::timeout(Duration::from_secs(15), next_msg(&mut s)).await {
        Ok(Some(w)) => w,
        Ok(None) => return End::Retry("the sync server closed the connection".into()),
        Err(_) => return End::Retry("the sync server didn't answer".into()),
    };
    let (manifest, server_svs, name, access, server) = match welcome {
        ServerMsg::Welcome {
            manifest,
            svs,
            name,
            access,
            server,
            ..
        } => (manifest, svs, name, access, server),
        ServerMsg::Error { reason, .. } => return End::Rejected(reason),
        _ => return End::Retry("the sync server said something unexpected".into()),
    };

    // Catch up both ways in one go.
    let Some(first) = host.with_ws(|ws| {
        ws.set_sync_enabled(true);
        ws.set_access(Some(access));
        let merged = ws.merge_manifest(&manifest).unwrap_or(false);
        ws.take_outgoing();
        let mut out = vec![ClientMsg::Manifest {
            manifest: ws.project().manifest().clone(),
        }];
        for d in ws.synced_docs() {
            if !access.can_edit(kind(ws, d)) {
                continue;
            }
            let sv = server_svs
                .get(&d)
                .and_then(|s| protocol::decode(s))
                .unwrap_or_else(|| vec![0]);
            if let Ok(diff) = ws.diff_since(d, &sv)
                && diff.len() > 2
            {
                out.push(ClientMsg::Update {
                    doc: d,
                    data: protocol::encode(&diff),
                });
            }
        }
        out.push(ClientMsg::Sync { svs: svs(ws) });
        (out, merged, ws.project().manifest().clone())
    }) else {
        return End::Stop;
    };
    let (out, merged, mut sent_manifest) = first;
    host.event(ClientEvent::Connected {
        name,
        access,
        server,
    });
    if merged {
        host.event(ClientEvent::Applied(Applied {
            changed: Vec::new(),
            manifest: true,
        }));
    }
    for m in &out {
        if let Err(e) = send(&mut s, m).await {
            return End::Retry(e);
        }
    }

    let mut tick = tokio::time::interval(Duration::from_millis(250));
    let mut ping = tokio::time::interval(Duration::from_secs(20));
    let mut pictures = tokio::time::interval(Duration::from_secs(2));
    let mut blobs = BlobState::default();
    loop {
        tokio::select! {
            _ = pictures.tick() => {
                let Some(msgs) = host.with_ws(|ws| blobs.next(ws)) else { return End::Stop };
                for m in &msgs {
                    if let Err(e) = send(&mut s, m).await {
                        return End::Retry(e);
                    }
                }
            }
            _ = tick.tick() => {
                let Some((manifest, updates)) = host.with_ws(|ws| {
                    let m = ws.project().manifest().clone();
                    (m, ws.take_outgoing())
                }) else { return End::Stop };
                if manifest != sent_manifest {
                    if let Err(e) = send(&mut s, &ClientMsg::Manifest { manifest: manifest.clone() }).await {
                        return End::Retry(e);
                    }
                    sent_manifest = manifest;
                }
                for (doc, u) in updates {
                    let msg = ClientMsg::Update { doc, data: protocol::encode(&u) };
                    if let Err(e) = send(&mut s, &msg).await {
                        // The change is in the document; the next catch-up sends it.
                        return End::Retry(e);
                    }
                }
            }
            _ = ping.tick() => {
                if s.send(Message::Ping(Vec::new().into())).await.is_err() {
                    return End::Retry("lost the connection to the sync server".into());
                }
            }
            cmd = rx.recv() => {
                let Some(cmd) = cmd else { return End::Stop };
                if let Err(e) = send(&mut s, &cmd).await {
                    return End::Retry(e);
                }
            }
            msg = next_msg(&mut s) => {
                let Some(msg) = msg else {
                    return End::Retry("lost the connection to the sync server".into());
                };
                if let Some(end) = on_server_msg(host, &mut s, &mut blobs, msg).await {
                    return end;
                }
            }
        }
    }
}

/// Which pictures this connection has offered and asked for.
#[derive(Default)]
struct BlobState {
    announced: std::collections::HashSet<String>,
    requested: std::collections::HashSet<String>,
}

impl BlobState {
    /// What to send this round: pictures to offer and pictures to ask for.
    fn next(&mut self, ws: &Workspace) -> Vec<ClientMsg> {
        let mut have = Vec::new();
        let mut get = Vec::new();
        for hash in ws.referenced_blobs() {
            if ws.has_blob(&hash) {
                if self.announced.insert(hash.clone()) {
                    have.push(hash);
                }
            } else if self.requested.insert(hash.clone()) {
                get.push(hash);
            }
        }
        let mut out = Vec::new();
        if !have.is_empty() {
            out.push(ClientMsg::HaveBlobs { hashes: have });
        }
        if !get.is_empty() {
            out.push(ClientMsg::GetBlobs { hashes: get });
        }
        out
    }
}

fn kind(ws: &Workspace, doc: Uuid) -> prepro_core::DocumentKind {
    ws.project()
        .manifest()
        .documents
        .iter()
        .find(|d| d.id == doc)
        .map(|d| d.kind)
        .unwrap_or(prepro_core::DocumentKind::Catalog)
}

async fn on_server_msg<H: Host>(
    host: &H,
    s: &mut Socket,
    blobs: &mut BlobState,
    msg: ServerMsg,
) -> Option<End> {
    match msg {
        ServerMsg::WantBlobs { hashes } => {
            for hash in hashes {
                let Some(Ok(bytes)) = host.with_ws(|ws| ws.blob_bytes(&hash)) else {
                    continue;
                };
                let msg = ClientMsg::PutBlob {
                    hash,
                    data: protocol::encode(&bytes),
                };
                if send(s, &msg).await.is_err() {
                    return Some(End::Retry("lost the connection".into()));
                }
            }
        }
        ServerMsg::Blob { hash, data } => {
            blobs.requested.remove(&hash);
            let bytes = protocol::decode(&data)?;
            let kept = host.with_ws(|ws| {
                ws.receive_blob(&hash, &bytes)
                    .map(|k| k.then(|| ws.project().comments_id()))
            })?;
            match kept {
                Ok(Some(comments)) => host.event(ClientEvent::Applied(Applied {
                    changed: vec![comments],
                    manifest: false,
                })),
                Ok(None) => {}
                Err(e) => host.event(ClientEvent::Error(e.to_string())),
            }
        }
        ServerMsg::BlobReady { hash } => {
            // Ask again on the next round if it's still missing here.
            blobs.requested.remove(&hash);
        }
        ServerMsg::Update { doc, data } => {
            let bytes = protocol::decode(&data)?;
            let applied = host.with_ws(|ws| ws.apply_remote(&[(doc, bytes)]))?;
            match applied {
                Ok(a) if a.any() => host.event(ClientEvent::Applied(a)),
                Ok(_) => {}
                Err(e) => host.event(ClientEvent::Error(e.to_string())),
            }
        }
        ServerMsg::Manifest { manifest } => {
            let changed = host.with_ws(|ws| ws.merge_manifest(&manifest))?;
            match changed {
                Ok(true) => host.event(ClientEvent::Applied(Applied {
                    changed: Vec::new(),
                    manifest: true,
                })),
                Ok(false) => {}
                Err(e) => host.event(ClientEvent::Error(e.to_string())),
            }
        }
        ServerMsg::Denied {
            doc,
            reason,
            snapshot,
        } => {
            if let (Some(doc), Some(snap)) = (doc, snapshot.and_then(|s| protocol::decode(&s))) {
                let _ = host.with_ws(|ws| ws.replace_doc(doc, &snap));
                host.event(ClientEvent::Applied(Applied {
                    changed: vec![doc],
                    manifest: false,
                }));
            }
            host.event(ClientEvent::Denied(reason));
        }
        ServerMsg::Access { access } => {
            host.with_ws(|ws| ws.set_access(Some(access)));
            host.event(ClientEvent::Access(access));
        }
        ServerMsg::Presence { people } => host.event(ClientEvent::Presence(people)),
        ServerMsg::Cursor { doc, data } => host.event(ClientEvent::Cursor { doc, data }),
        ServerMsg::Members { members } => host.event(ClientEvent::Members(members)),
        ServerMsg::Knocks { knocks } => host.event(ClientEvent::Knocks(knocks)),
        ServerMsg::Mail { settings } => host.event(ClientEvent::Mail(settings)),
        ServerMsg::MailSent { ok, message } => host.event(ClientEvent::MailSent { ok, message }),
        ServerMsg::Error { reason, fatal } => {
            if reason == "resync" {
                let svs = host.with_ws(|ws| svs(ws))?;
                if send(s, &ClientMsg::Sync { svs }).await.is_err() {
                    return Some(End::Retry("lost the connection".into()));
                }
            } else if fatal {
                return Some(End::Rejected(reason));
            } else {
                host.event(ClientEvent::Error(reason));
            }
        }
        ServerMsg::Welcome { .. } | ServerMsg::Created { .. } => {}
    }
    None
}
