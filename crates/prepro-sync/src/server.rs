//! The self-hosted sync server. One binary (or one Docker container, or a
//! thread inside the desktop app for "Host from this computer") serves any
//! number of projects. It keeps a full copy of each project, so it doubles
//! as a backup, relays changes between computers, and checks every change
//! against the sender's access, because a CRDT on its own can't.
//!
//! ```text
//! <data>/
//!   setup-code                 needed to put a new project on the server
//!   projects/<project id>/
//!     project/                 an ordinary Pre-Pro Suite project folder
//!     members.json             who may connect, with their access
//! ```

use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as UrlPath, State};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use futures_util::StreamExt;
use prepro_core::{Access, DocumentKind, Manifest, Uuid, Workspace};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::alerts::{MailSettings, Pending, compose, compose_mention, compose_published};
use crate::protocol::{self, ClientMsg, Member, PROTOCOL, Present, ServerMsg};

/// How the server presents itself and where it keeps things.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub data_dir: PathBuf,
    /// The address people use to reach this server, for invite links,
    /// e.g. `http://192.168.1.20:7878` or `https://sync.myfilm.com`.
    pub public_url: String,
    /// The server's name as the app shows it, e.g. "Sam's laptop".
    pub name: String,
    /// Needed to put a new project on the server. Read from
    /// `<data>/setup-code` (made on first start) when `None`.
    pub setup_code: Option<String>,
    /// How long the schedule must stay unchanged before alerts go out.
    pub alert_quiet: Duration,
    /// People on the same network may ask to join (`/knock`), and the
    /// producer lets them in. On for "Host from this computer" only.
    pub knocks: bool,
}

impl ServerConfig {
    /// Three quiet minutes before an alert, so a burst of edits sends one email.
    pub const ALERT_QUIET: Duration = Duration::from_secs(180);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredMember {
    id: Uuid,
    name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    role: String,
    access: Access,
    token: String,
    #[serde(default = "yes")]
    alerts: bool,
    /// When they first signed in with their link (app or phone), RFC 3339.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joined: Option<String>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Members {
    members: Vec<StoredMember>,
}

/// A message for the connections in one room.
#[derive(Debug, Clone)]
struct Envelope {
    /// The connection that caused it; it doesn't get its own echo.
    from: u64,
    /// Only for this member's connections, when set.
    to: Option<Uuid>,
    msg: ServerMsg,
}

/// One project on the server.
pub(crate) struct Room {
    dir: PathBuf,
    pub(crate) ws: Mutex<Workspace>,
    members: Mutex<Members>,
    tx: broadcast::Sender<Envelope>,
    present: Mutex<BTreeMap<u64, Present>>,
    mail: Mutex<Option<MailSettings>>,
    pending: Mutex<Pending>,
    /// Call sheets just published (day, version), to email out.
    pub(crate) announce: Mutex<Vec<(Uuid, u32)>>,
    /// New comments that mention someone with `@`, to email them.
    mentioned: Mutex<Vec<prepro_core::Comment>>,
    /// People asking to join from the same network. Kept in memory only.
    knocks: Mutex<Vec<Knock>>,
}

/// Someone asking to join from the same network.
#[derive(Debug, Clone)]
struct Knock {
    id: Uuid,
    name: String,
    at: std::time::Instant,
    /// `None` while waiting; then their link, or "" when turned away.
    answer: Option<String>,
}

/// At most this many people wait at once, so a stray script can't flood the producer.
const MAX_WAITING: usize = 8;
/// Unanswered knocks, and answers nobody picked up, go away after this.
const KNOCK_TTL: Duration = Duration::from_secs(15 * 60);

impl Room {
    fn save_mail(&self, m: &Option<MailSettings>) -> std::io::Result<()> {
        let path = self.dir.join("mail.json");
        match m {
            None => match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
            Some(m) => {
                let tmp = self.dir.join(".mail.json.tmp");
                std::fs::write(&tmp, serde_json::to_vec_pretty(m)?)?;
                restrict(&tmp);
                std::fs::rename(&tmp, path)
            }
        }
    }

    fn save_members(&self, m: &Members) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(m)?;
        let tmp = self.dir.join(".members.json.tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, self.dir.join("members.json"))
    }

    fn knocks_msg(&self) -> ServerMsg {
        let knocks = self
            .knocks
            .lock()
            .map(|k| {
                k.iter()
                    .filter(|k| k.answer.is_none() && k.at.elapsed() < KNOCK_TTL)
                    .map(|k| protocol::KnockView {
                        id: k.id,
                        name: k.name.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        ServerMsg::Knocks { knocks }
    }

    /// Tells every producer who is waiting.
    fn send_knocks(&self) {
        let producers: Vec<Uuid> = self
            .members
            .lock()
            .map(|ms| {
                ms.members
                    .iter()
                    .filter(|m| m.access.producer)
                    .map(|m| m.id)
                    .collect()
            })
            .unwrap_or_default();
        let msg = self.knocks_msg();
        for p in producers {
            self.send(0, Some(p), msg.clone());
        }
    }

    fn member(&self, id: Uuid) -> Option<StoredMember> {
        self.members
            .lock()
            .ok()?
            .members
            .iter()
            .find(|m| m.id == id)
            .cloned()
    }

    pub(crate) fn send(&self, from: u64, to: Option<Uuid>, msg: ServerMsg) {
        let _ = self.tx.send(Envelope { from, to, msg });
    }

    fn presence(&self) -> ServerMsg {
        let people = self
            .present
            .lock()
            .map(|p| p.values().cloned().collect())
            .unwrap_or_default();
        ServerMsg::Presence { people }
    }
}

pub struct Server {
    cfg: ServerConfig,
    setup_code: String,
    /// Recent wrong setup codes, so nobody can guess it by trying fast.
    bad_setup: Mutex<Vec<std::time::Instant>>,
    rooms: Mutex<HashMap<Uuid, Arc<Room>>>,
    next_conn: AtomicU64,
}

/// Wrong setup codes allowed in [`SETUP_WINDOW`] before the server stops checking.
const SETUP_TRIES: usize = 10;
const SETUP_WINDOW: Duration = Duration::from_secs(10 * 60);

/// Compares secrets in the same time whatever they hold, so timing gives nothing away.
fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn err(reason: impl Into<String>) -> ServerMsg {
    ServerMsg::Error {
        reason: reason.into(),
        fatal: false,
    }
}

fn fatal(reason: impl Into<String>) -> ServerMsg {
    ServerMsg::Error {
        reason: reason.into(),
        fatal: true,
    }
}

impl Server {
    /// Opens the data folder and every project in it.
    pub fn open(cfg: ServerConfig) -> std::io::Result<Arc<Self>> {
        let projects = cfg.data_dir.join("projects");
        std::fs::create_dir_all(&projects)?;
        let setup_code = match &cfg.setup_code {
            Some(c) => c.clone(),
            None => {
                let path = cfg.data_dir.join("setup-code");
                match std::fs::read_to_string(&path) {
                    Ok(c) if !c.trim().is_empty() => c.trim().to_owned(),
                    _ => {
                        let c = Uuid::new_v4().simple().to_string()[..12].to_owned();
                        std::fs::write(&path, &c)?;
                        c
                    }
                }
            }
        };
        let mut rooms = HashMap::new();
        for entry in std::fs::read_dir(&projects)?.flatten() {
            let dir = entry.path();
            let Some(id) = dir
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| Uuid::parse_str(n).ok())
            else {
                continue;
            };
            match open_room(&dir) {
                Ok(room) => {
                    rooms.insert(id, Arc::new(room));
                }
                Err(e) => eprintln!("skipping project {id}: {e}"),
            }
        }
        Ok(Arc::new(Self {
            cfg,
            setup_code,
            bad_setup: Mutex::new(Vec::new()),
            rooms: Mutex::new(rooms),
            next_conn: AtomicU64::new(1),
        }))
    }

    pub fn setup_code(&self) -> &str {
        &self.setup_code
    }

    pub fn public_url(&self) -> &str {
        &self.cfg.public_url
    }

    pub fn link(&self, token: &str) -> String {
        format!("{}/join/{token}", self.cfg.public_url.trim_end_matches('/'))
    }

    /// Projects on this server, by id and title.
    pub fn projects(&self) -> Vec<(Uuid, String)> {
        let rooms = self.rooms.lock().map(|r| r.clone()).unwrap_or_default();
        rooms
            .iter()
            .filter_map(|(id, r)| Some((*id, r.ws.lock().ok()?.project().manifest().title.clone())))
            .collect()
    }

    /// The first producer's token for a project, for the host computer to
    /// sign itself back in.
    pub fn producer_token(&self, project: Uuid) -> Option<String> {
        let room = self.rooms.lock().ok()?.get(&project)?.clone();
        let ms = room.members.lock().ok()?;
        ms.members
            .iter()
            .find(|m| m.access.producer)
            .map(|m| m.token.clone())
    }

    pub(crate) fn find_token(&self, token: &str) -> Option<(Arc<Room>, StoredMember)> {
        if token.len() < 32 {
            return None;
        }
        let rooms = self.rooms.lock().ok()?;
        for room in rooms.values() {
            let found = room
                .members
                .lock()
                .ok()?
                .members
                .iter()
                .find(|m| same_secret(&m.token, token))
                .cloned();
            if let Some(m) = found {
                return Some((room.clone(), m));
            }
        }
        None
    }

    fn create_project(
        &self,
        setup_code: &str,
        owner_name: &str,
        owner_email: &str,
        manifest: &Manifest,
    ) -> Result<String, String> {
        {
            let mut bad = self.bad_setup.lock().map_err(|_| "server error")?;
            bad.retain(|t| t.elapsed() < SETUP_WINDOW);
            if bad.len() >= SETUP_TRIES {
                return Err("too many wrong setup codes; wait ten minutes, then try again".into());
            }
            if !same_secret(setup_code.trim(), &self.setup_code) {
                bad.push(std::time::Instant::now());
                return Err("that setup code isn't right for this server".into());
            }
        }
        let mut rooms = self.rooms.lock().map_err(|_| "server error")?;
        if rooms.contains_key(&manifest.id) {
            return Err(
                "this production is already on the server; join it with an invite link instead"
                    .into(),
            );
        }
        let dir = self
            .cfg
            .data_dir
            .join("projects")
            .join(manifest.id.to_string());
        let ws = Workspace::create_from_manifest(dir.join("project"), manifest)
            .map_err(|e| e.to_string())?;
        let token = new_token();
        let owner = StoredMember {
            id: Uuid::new_v4(),
            name: if owner_name.trim().is_empty() {
                "Producer".into()
            } else {
                owner_name.trim().to_owned()
            },
            email: owner_email.trim().to_owned(),
            role: "Producer".into(),
            access: Access::FULL,
            token: token.clone(),
            alerts: true,
            joined: None,
        };
        let (tx, _) = broadcast::channel(256);
        let room = Room {
            dir,
            ws: Mutex::new(ws),
            members: Mutex::new(Members::default()),
            tx,
            present: Mutex::new(BTreeMap::new()),
            mail: Mutex::new(None),
            pending: Mutex::new(Pending::default()),
            announce: Mutex::new(Vec::new()),
            mentioned: Mutex::new(Vec::new()),
            knocks: Mutex::new(Vec::new()),
        };
        let members = Members {
            members: vec![owner],
        };
        room.save_members(&members).map_err(|e| e.to_string())?;
        *room.members.lock().map_err(|_| "server error")? = members;
        rooms.insert(manifest.id, Arc::new(room));
        Ok(token)
    }

    /// The HTTP routes: the sync socket, plus the phone view.
    pub fn router(self: &Arc<Self>) -> Router {
        Router::new()
            .route("/", get(home))
            .route("/sync", get(sync_socket))
            .route("/knock", axum::routing::post(knock))
            .route("/knock/{id}", get(knock_status))
            .route("/knock/names/{project}", get(knock_names))
            .merge(crate::phone::routes())
            .with_state(self.clone())
    }

    /// Serves until `shutdown` resolves.
    pub async fn serve(
        self: Arc<Self>,
        listener: tokio::net::TcpListener,
        shutdown: impl std::future::Future<Output = ()> + Send + 'static,
    ) -> std::io::Result<()> {
        let app = self.router();
        let alerts = tokio::spawn(alert_loop(self.clone()));
        let _stop_alerts = AbortOnDrop(alerts);
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(shutdown)
        .await
    }
}

fn open_room(dir: &Path) -> Result<Room, String> {
    let ws = Workspace::open(dir.join("project")).map_err(|e| e.to_string())?;
    let mut members: Members = std::fs::read_to_string(dir.join("members.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let merged = merge_duplicates(&mut members);
    let mail = std::fs::read_to_string(dir.join("mail.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let (tx, _) = broadcast::channel(256);
    let room = Room {
        dir: dir.to_path_buf(),
        ws: Mutex::new(ws),
        members: Mutex::new(members),
        tx,
        present: Mutex::new(BTreeMap::new()),
        mail: Mutex::new(mail),
        pending: Mutex::new(Pending::default()),
        announce: Mutex::new(Vec::new()),
        mentioned: Mutex::new(Vec::new()),
        knocks: Mutex::new(Vec::new()),
    };
    if merged {
        let ms = room.members.lock().map_err(|_| "members locked")?;
        room.save_members(&ms).map_err(|e| e.to_string())?;
        drop(ms);
    }
    Ok(room)
}

/// Keeps a secrets file readable by its owner only, where the system allows.
fn restrict(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Sends alerts for every project whose schedule has gone quiet.
async fn alert_loop(server: Arc<Server>) {
    let mut tick = tokio::time::interval(
        Duration::from_secs(5).min(server.cfg.alert_quiet.max(Duration::from_millis(200))),
    );
    loop {
        tick.tick().await;
        let rooms: Vec<Arc<Room>> = server
            .rooms
            .lock()
            .map(|r| r.values().cloned().collect())
            .unwrap_or_default();
        for room in rooms {
            let by = room
                .pending
                .lock()
                .ok()
                .and_then(|mut p| p.take_if_ready(server.cfg.alert_quiet));
            let published: Vec<(Uuid, u32)> = room
                .announce
                .lock()
                .map(|mut a| std::mem::take(&mut *a))
                .unwrap_or_default();
            let mentioned: Vec<prepro_core::Comment> = room
                .mentioned
                .lock()
                .map(|mut a| std::mem::take(&mut *a))
                .unwrap_or_default();
            if by.is_none() && published.is_empty() && mentioned.is_empty() {
                continue;
            }
            let Some(mail) = room.mail.lock().ok().and_then(|m| m.clone()) else {
                continue;
            };
            let recipients: Vec<StoredMember> = room
                .members
                .lock()
                .map(|ms| {
                    ms.members
                        .iter()
                        .filter(|m| m.alerts && m.email.contains('@'))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let emails: Vec<(String, String, String, String)> = {
                let Ok(ws) = room.ws.lock() else { continue };
                let mut out = Vec::new();
                if let Some(by) = &by {
                    for m in recipients.iter().filter(|m| !by.contains(&m.name)) {
                        let (subject, body) = compose(&ws, &m.name, by, &server.link(&m.token));
                        out.push((m.email.clone(), m.name.clone(), subject, body));
                    }
                }
                for (day, version) in &published {
                    let Ok(p) = ws.published_call_sheet(*day, *version) else {
                        continue;
                    };
                    for m in recipients.iter().filter(|m| m.name != p.by) {
                        let (subject, body) =
                            compose_published(&p, &m.name, &server.link(&m.token));
                        out.push((m.email.clone(), m.name.clone(), subject, body));
                    }
                }
                let title = ws.project().manifest().title.clone();
                for c in &mentioned {
                    for m in recipients.iter().filter(|m| {
                        !m.name.eq_ignore_ascii_case(&c.author)
                            && c.mentions.iter().any(|n| n.eq_ignore_ascii_case(&m.name))
                    }) {
                        let (subject, body) =
                            compose_mention(&title, c, &m.name, &server.link(&m.token));
                        out.push((m.email.clone(), m.name.clone(), subject, body));
                    }
                }
                out
            };
            for (to, name, subject, body) in emails {
                if let Err(e) = mail.send(&to, &name, &subject, &body).await {
                    eprintln!("alert to {to} failed: {e}");
                }
            }
        }
    }
}

async fn home(State(server): State<Arc<Server>>) -> Html<String> {
    let n = server.projects().len();
    Html(format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'>\
         <title>Pre-Pro Suite sync server</title>\
         <body style='font-family:system-ui;max-width:34rem;margin:3rem auto;padding:0 1rem'>\
         <h1>Pre-Pro Suite sync server</h1><p>Running, with {n} production{}. \
         Open your invite link to see today's call sheet, or paste it into the Pre-Pro Suite app to join.</p>",
        if n == 1 { "" } else { "s" }
    ))
}

async fn sync_socket(State(server): State<Arc<Server>>, upgrade: WebSocketUpgrade) -> Response {
    upgrade
        .max_message_size(64 << 20)
        .on_upgrade(move |socket| handle(server, socket))
        .into_response()
}

async fn send(socket: &mut WebSocket, msg: &ServerMsg) -> bool {
    match serde_json::to_string(msg) {
        Ok(text) => socket.send(Message::Text(text.into())).await.is_ok(),
        Err(_) => false,
    }
}

async fn recv(socket: &mut WebSocket) -> Option<ClientMsg> {
    loop {
        match socket.next().await? {
            Ok(Message::Text(t)) => match serde_json::from_str(&t) {
                Ok(m) => return Some(m),
                Err(_) => continue,
            },
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => continue,
        }
    }
}

async fn handle(server: Arc<Server>, mut socket: WebSocket) {
    let conn = server.next_conn.fetch_add(1, Ordering::SeqCst);
    // Before Hello: maybe a CreateProject, then Hello.
    let (room, member_id) = loop {
        let Some(msg) = recv(&mut socket).await else {
            return;
        };
        match msg {
            ClientMsg::CreateProject {
                setup_code,
                owner_name,
                owner_email,
                manifest,
            } => match server.create_project(&setup_code, &owner_name, &owner_email, &manifest) {
                Ok(token) => {
                    let link = server.link(&token);
                    if !send(&mut socket, &ServerMsg::Created { token, link }).await {
                        return;
                    }
                }
                Err(e) => {
                    send(&mut socket, &fatal(e)).await;
                    return;
                }
            },
            ClientMsg::Hello {
                token, protocol, ..
            } => {
                if protocol > PROTOCOL {
                    send(
                        &mut socket,
                        &fatal("the app is newer than this sync server; update the server"),
                    )
                    .await;
                    return;
                }
                match server.find_token(&token) {
                    Some((room, m)) => break (room, m.id),
                    None => {
                        send(
                            &mut socket,
                            &fatal("this invite link isn't valid any more; ask your producer for a new one"),
                        )
                        .await;
                        return;
                    }
                }
            }
            _ => {
                send(&mut socket, &fatal("say hello first")).await;
                return;
            }
        }
    };

    let mut rx = room.tx.subscribe();
    let welcome = {
        let Some(member) = room.member(member_id) else {
            return;
        };
        let Ok(ws) = room.ws.lock() else { return };
        let svs = ws
            .synced_docs()
            .into_iter()
            .filter_map(|d| Some((d, protocol::encode(&ws.state_vector(d).ok()?))))
            .collect();
        ServerMsg::Welcome {
            member: member.id,
            name: member.name.clone(),
            access: member.access,
            manifest: ws.project().manifest().clone(),
            svs,
            server: server.cfg.name.clone(),
        }
    };
    if !send(&mut socket, &welcome).await {
        return;
    }
    mark_joined(&server, &room, member_id);
    if let Some(m) = room.member(member_id)
        && let Ok(mut p) = room.present.lock()
    {
        p.insert(
            conn,
            Present {
                member: m.id,
                name: m.name,
                place: "home".into(),
            },
        );
    }
    room.send(0, None, room.presence());
    if room.member(member_id).is_some_and(|m| m.access.producer)
        && !send(&mut socket, &room.knocks_msg()).await
    {
        return;
    }

    loop {
        tokio::select! {
            incoming = socket.next() => {
                let text = match incoming {
                    Some(Ok(Message::Text(t))) => t,
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => continue,
                };
                let Ok(msg) = serde_json::from_str::<ClientMsg>(&text) else {
                    if !send(&mut socket, &err("the server didn't understand a message")).await { break; }
                    continue;
                };
                // Access is read fresh each time: the producer may change it.
                let Some(member) = room.member(member_id) else {
                    send(&mut socket, &fatal("you were removed from this production")).await;
                    break;
                };
                if let ClientMsg::SendInvite { member: who } = &msg {
                    if !member.access.producer {
                        if !send(&mut socket, &err("only the producer can manage the crew list")).await { break; }
                        continue;
                    }
                    let mail = room.mail.lock().ok().and_then(|m| m.clone());
                    let title = room.ws.lock().map(|w| w.project().manifest().title.clone()).unwrap_or_default();
                    let target = room.member(*who);
                    let (room2, me, from) = (room.clone(), member.id, member.name.clone());
                    let link = target.as_ref().map(|t| server.link(&t.token)).unwrap_or_default();
                    tokio::spawn(async move {
                        let result = match (mail, target) {
                            (None, _) => Err("set up email alerts first".to_string()),
                            (_, None) => Err("that person isn't on the list anymore".to_string()),
                            (Some(_), Some(t)) if t.email.trim().is_empty() => Err(format!("{} has no email address", t.name)),
                            (Some(m), Some(t)) => {
                                let (subject, body) = crate::alerts::compose_invite(&title, &t.name, &from, &link);
                                m.send(&t.email, &t.name, &subject, &body).await.map(|()| format!("Emailed {} their link.", t.name))
                            }
                        };
                        let msg = match result {
                            Ok(message) => ServerMsg::MailSent { ok: true, message },
                            Err(e) => ServerMsg::MailSent { ok: false, message: e },
                        };
                        room2.send(0, Some(me), msg);
                    });
                    continue;
                }
                if let ClientMsg::TestMail { to } = &msg {
                    if !member.access.producer {
                        if !send(&mut socket, &err("only the producer can manage email alerts")).await { break; }
                        continue;
                    }
                    let mail = room.mail.lock().ok().and_then(|m| m.clone());
                    let (to, title) = (to.clone(), room.ws.lock().map(|w| w.project().manifest().title.clone()).unwrap_or_default());
                    let room2 = room.clone();
                    let me = member.id;
                    tokio::spawn(async move {
                        let result = match mail {
                            None => Err("set up the email account first".to_string()),
                            Some(m) => m.send(&to, "", &format!("{title}: test alert"),
                                "This is a test from your production's Pre-Pro Suite sync server. Alerts work.\n").await,
                        };
                        let msg = match result {
                            Ok(()) => ServerMsg::MailSent { ok: true, message: format!("Sent a test email to {to}.") },
                            Err(e) => ServerMsg::MailSent { ok: false, message: e },
                        };
                        room2.send(0, Some(me), msg);
                    });
                    continue;
                }
                let replies = on_message(&server, &room, conn, &member, msg);
                let mut ok = true;
                for r in replies {
                    if !send(&mut socket, &r).await { ok = false; break; }
                }
                if !ok { break; }
            }
            env = rx.recv() => {
                let env = match env {
                    Ok(e) => e,
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        // Fell behind: the app re-syncs from state vectors.
                        if !send(&mut socket, &err("resync")).await { break; }
                        continue;
                    }
                    Err(_) => break,
                };
                if env.from == conn || env.to.is_some_and(|t| t != member_id) {
                    continue;
                }
                if !send(&mut socket, &env.msg).await { break; }
                // Removed, or given a new link: this connection ends now.
                if env.to == Some(member_id) && matches!(env.msg, ServerMsg::Error { fatal: true, .. }) {
                    break;
                }
            }
        }
    }
    if let Ok(mut p) = room.present.lock() {
        p.remove(&conn);
    }
    room.send(conn, None, room.presence());
}

fn kind_of(ws: &Workspace, doc: Uuid) -> Option<DocumentKind> {
    ws.project()
        .manifest()
        .documents
        .iter()
        .find(|d| d.id == doc)
        .map(|d| d.kind)
}

/// Handles one message from a signed-in member. Returns replies for them;
/// anything for others goes out through the room.
fn on_message(
    server: &Server,
    room: &Room,
    conn: u64,
    member: &StoredMember,
    msg: ClientMsg,
) -> Vec<ServerMsg> {
    let access = member.access;
    match msg {
        ClientMsg::Hello { .. } | ClientMsg::CreateProject { .. } => {
            vec![err("already signed in")]
        }
        ClientMsg::Manifest { manifest } => {
            let Ok(mut ws) = room.ws.lock() else {
                return vec![];
            };
            // Keep only what this person may add or change.
            let mut allowed = ws.project().manifest().clone();
            for d in &manifest.documents {
                if access.can_edit(d.kind) && !allowed.documents.iter().any(|x| x.id == d.id) {
                    allowed.documents.push(d.clone());
                }
            }
            // Deleting a script takes the right to change scripts.
            for id in &manifest.removed {
                let kind = allowed
                    .documents
                    .iter()
                    .find(|d| d.id == *id)
                    .map(|d| d.kind);
                if access.can_edit(prepro_core::DocumentKind::Script)
                    && kind.is_none_or(|k| k == prepro_core::DocumentKind::Script)
                    && !allowed.removed.contains(id)
                {
                    allowed.removed.push(*id);
                }
            }
            if access.producer {
                allowed.title = manifest.title.clone();
                allowed.palette = manifest.palette.clone();
                allowed.pro = manifest.pro.clone();
                allowed.updated_at = manifest.updated_at;
            }
            match ws.merge_manifest(&allowed) {
                Ok(true) => {
                    let m = ws.project().manifest().clone();
                    room.send(conn, None, ServerMsg::Manifest { manifest: m });
                    vec![]
                }
                Ok(false) => vec![],
                Err(e) => vec![err(e.to_string())],
            }
        }
        ClientMsg::Sync { svs } => {
            let Ok(ws) = room.ws.lock() else {
                return vec![];
            };
            ws.synced_docs()
                .into_iter()
                .filter_map(|d| {
                    let sv = svs
                        .get(&d)
                        .and_then(|s| protocol::decode(s))
                        .unwrap_or_else(|| vec![0]);
                    let diff = ws.diff_since(d, &sv).ok()?;
                    // An empty v1 update is two zero bytes.
                    (diff.len() > 2).then(|| ServerMsg::Update {
                        doc: d,
                        data: protocol::encode(&diff),
                    })
                })
                .collect()
        }
        ClientMsg::Update { doc, data } => {
            let Some(bytes) = protocol::decode(&data) else {
                return vec![err("a change arrived damaged")];
            };
            let Ok(mut ws) = room.ws.lock() else {
                return vec![];
            };
            let Some(kind) = kind_of(&ws, doc) else {
                return vec![err(
                    "a change arrived for paperwork the server doesn't know yet",
                )];
            };
            // Allowed in this document; each part changed is checked too
            // (someone may edit the shot list but not the breakdown).
            let parts_ok = || {
                ws.roots_touched(doc, &bytes)
                    .is_some_and(|roots| roots.iter().all(|r| access.can_edit_root(kind, r)))
            };
            if !access.can_edit(kind) || (!access.producer && !parts_ok()) {
                let snapshot = ws.full_state(doc).ok().map(|s| protocol::encode(&s));
                return vec![ServerMsg::Denied {
                    doc: Some(doc),
                    reason: format!(
                        "your access is {}, so changes to that paperwork weren't kept",
                        access.describe().to_lowercase()
                    ),
                    snapshot,
                }];
            }
            let before = ws.published_keys();
            let old_comments: std::collections::HashSet<Uuid> = if kind == DocumentKind::Comments {
                ws.comments(None).into_iter().map(|c| c.id).collect()
            } else {
                Default::default()
            };
            match ws.apply_remote(&[(doc, bytes.clone())]) {
                Ok(applied) if !applied.changed.is_empty() => {
                    if kind == DocumentKind::Comments {
                        let new: Vec<_> = ws
                            .comments(None)
                            .into_iter()
                            .filter(|c| !old_comments.contains(&c.id) && !c.mentions.is_empty())
                            .collect();
                        if !new.is_empty()
                            && let Ok(mut m) = room.mentioned.lock()
                        {
                            m.extend(new);
                        }
                    }
                    let published: Vec<(Uuid, u32)> = if true {
                        ws.published_keys().difference(&before).copied().collect()
                    } else {
                        Vec::new()
                    };
                    drop(ws);
                    if !published.is_empty() {
                        // A publish gets its own email instead of the
                        // "schedule changed" one.
                        if let Ok(mut a) = room.announce.lock() {
                            a.extend(published);
                        }
                    } else if kind == DocumentKind::Stripboard
                        && let Ok(mut p) = room.pending.lock()
                    {
                        p.note(&member.name);
                    }
                    room.send(conn, None, ServerMsg::Update { doc, data });
                    vec![]
                }
                Ok(_) => vec![],
                Err(e) => vec![err(e.to_string())],
            }
        }
        ClientMsg::Presence { place } => {
            if let Ok(mut p) = room.present.lock()
                && let Some(me) = p.get_mut(&conn)
            {
                me.place = place.chars().take(40).collect();
            }
            room.send(0, None, room.presence());
            vec![]
        }
        ClientMsg::Rename { name } => {
            let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
            if name.is_empty() {
                return vec![err("type your name")];
            }
            let me = member.id;
            let out = change_members(server, room, |ms| {
                if ms
                    .members
                    .iter()
                    .any(|m| m.id != me && same_name(&m.name, &name))
                {
                    return Err("someone else on the team already has that name");
                }
                let m = ms
                    .members
                    .iter_mut()
                    .find(|m| m.id == me)
                    .ok_or("no such person")?;
                m.name = name.clone();
                Ok(())
            });
            if matches!(out.first(), Some(ServerMsg::Error { .. })) {
                return out;
            }
            if let Ok(mut p) = room.present.lock() {
                for v in p.values_mut().filter(|v| v.member == me) {
                    v.name = name.clone();
                }
            }
            room.send(0, None, room.presence());
            // Producers see the new name on the team list (only they get
            // links and emails, so each is sent their own copy).
            let producers: Vec<Uuid> = room
                .members
                .lock()
                .map(|ms| {
                    ms.members
                        .iter()
                        .filter(|m| m.access.producer && m.id != me)
                        .map(|m| m.id)
                        .collect()
                })
                .unwrap_or_default();
            for p in producers {
                room.send(0, Some(p), members_msg(server, room));
            }
            vec![members_view(server, room, access.producer)]
        }
        ClientMsg::Cursor { doc, data } => {
            // Cursors are small; anything bigger isn't one.
            if data.len() <= 8 * 1024 {
                room.send(conn, None, ServerMsg::Cursor { doc, data });
            }
            vec![]
        }
        ClientMsg::TestMail { .. } | ClientMsg::SendInvite { .. } => vec![],
        ClientMsg::HaveBlobs { hashes } => {
            let Ok(ws) = room.ws.lock() else {
                return vec![];
            };
            let want: Vec<String> = hashes
                .into_iter()
                .take(500)
                .filter(|h| !ws.has_blob(h))
                .collect();
            if want.is_empty() {
                vec![]
            } else {
                vec![ServerMsg::WantBlobs { hashes: want }]
            }
        }
        ClientMsg::PutBlob { hash, data } => {
            let Some(bytes) = protocol::decode(&data) else {
                return vec![err("a picture arrived damaged")];
            };
            let Ok(mut ws) = room.ws.lock() else {
                return vec![];
            };
            match ws.receive_blob(&hash, &bytes) {
                Ok(true) => {
                    drop(ws);
                    room.send(conn, None, ServerMsg::BlobReady { hash });
                    vec![]
                }
                Ok(false) => vec![err("a picture arrived damaged or too big")],
                Err(e) => vec![err(e.to_string())],
            }
        }
        ClientMsg::GetBlobs { hashes } => {
            let Ok(ws) = room.ws.lock() else {
                return vec![];
            };
            hashes
                .into_iter()
                .take(50)
                .filter_map(|hash| {
                    let bytes = ws.blob_bytes(&hash).ok()?;
                    Some(ServerMsg::Blob {
                        data: protocol::encode(&bytes),
                        hash,
                    })
                })
                .collect()
        }
        // Crew may see who's on the team and what each person can change,
        // but never their links or email addresses.
        ClientMsg::Members if !access.producer => vec![members_view(server, room, false)],
        ClientMsg::GetMail
        | ClientMsg::SetMail { .. }
        | ClientMsg::Invite { .. }
        | ClientMsg::Answer { .. }
        | ClientMsg::UpdateMember { .. }
        | ClientMsg::RemoveMember { .. }
        | ClientMsg::NewLink { .. }
            if !access.producer =>
        {
            vec![err("only the producer can manage the crew list")]
        }
        ClientMsg::Members => vec![members_msg(server, room)],
        ClientMsg::GetMail => vec![mail_msg(room)],
        ClientMsg::SetMail { settings } => {
            let Ok(mut current) = room.mail.lock() else {
                return vec![];
            };
            let next = settings.map(|mut s| {
                if s.password.is_empty()
                    && let Some(old) = current.as_ref()
                {
                    s.password = old.password.clone();
                }
                if s.port == 0 {
                    s.port = if s.security == "tls" { 465 } else { 587 };
                }
                s
            });
            if let Err(e) = room.save_mail(&next) {
                return vec![err(e.to_string())];
            }
            *current = next;
            drop(current);
            vec![mail_msg(room)]
        }
        ClientMsg::Answer {
            knock,
            role,
            person,
        } => {
            let Some(asked) = room.knocks.lock().ok().and_then(|k| {
                k.iter()
                    .find(|k| k.id == knock && k.answer.is_none())
                    .map(|k| k.name.clone())
            }) else {
                return vec![err("they stopped waiting")];
            };
            let name = person
                .map(|p| p.trim().chars().take(60).collect::<String>())
                .filter(|p| !p.is_empty())
                .unwrap_or(asked);
            let mut replies = Vec::new();
            // Someone already on the list comes back as themselves, never as a copy.
            let existing = room.members.lock().ok().and_then(|ms| {
                ms.members
                    .iter()
                    .find(|m| same_name(&m.name, &name))
                    .map(|m| m.token.clone())
            });
            let answer = match (role, existing) {
                (Some(_), Some(token)) => server.link(&token),
                (Some(role), None) => {
                    let token = new_token();
                    let role = role.trim().to_owned();
                    replies = change_members(server, room, |ms| {
                        ms.members.push(StoredMember {
                            id: Uuid::new_v4(),
                            name,
                            email: String::new(),
                            access: Access::for_role(&role),
                            role,
                            token: token.clone(),
                            alerts: true,
                            joined: None,
                        });
                        Ok(())
                    });
                    if replies.iter().any(|r| matches!(r, ServerMsg::Error { .. })) {
                        return replies;
                    }
                    server.link(&token)
                }
                (None, _) => String::new(),
            };
            if let Ok(mut k) = room.knocks.lock()
                && let Some(k) = k.iter_mut().find(|k| k.id == knock)
            {
                k.answer = Some(answer);
                k.at = std::time::Instant::now();
            }
            room.send_knocks();
            replies
        }
        ClientMsg::Invite {
            name,
            email,
            role,
            access: given,
        } => {
            let role = role.trim().to_owned();
            let given = given.unwrap_or_else(|| Access::for_role(&role));
            let name = name.trim();
            if name.is_empty() {
                return vec![err("give the person a name")];
            }
            if room
                .members
                .lock()
                .is_ok_and(|ms| ms.members.iter().any(|m| same_name(&m.name, name)))
            {
                return vec![err(format!(
                    "{name} is already invited; copy their link from the list instead"
                ))];
            }
            change_members(server, room, |ms| {
                ms.members.push(StoredMember {
                    id: Uuid::new_v4(),
                    name: name.to_owned(),
                    email: email.trim().to_owned(),
                    role,
                    access: given,
                    token: new_token(),
                    alerts: true,
                    joined: None,
                });
                Ok(())
            })
        }
        ClientMsg::UpdateMember {
            member: id,
            name,
            email,
            role,
            access: new_access,
            alerts,
        } => {
            let out = change_members(server, room, |ms| {
                let producers = ms.members.iter().filter(|m| m.access.producer).count();
                let m = ms
                    .members
                    .iter_mut()
                    .find(|m| m.id == id)
                    .ok_or("no such person")?;
                if let Some(n) = name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                    m.name = n.to_owned();
                }
                if let Some(e) = email {
                    m.email = e.trim().to_owned();
                }
                if let Some(a) = alerts {
                    m.alerts = a;
                }
                let role = role.map(|r| r.trim().to_owned());
                let new_access = new_access.or_else(|| role.as_deref().map(Access::for_role));
                if let Some(a) = new_access
                    && m.access.producer
                    && !a.producer
                    && producers == 1
                {
                    return Err("someone has to stay producer");
                }
                if let Some(r) = role {
                    m.role = r;
                }
                if let Some(a) = new_access {
                    m.access = a;
                }
                Ok(())
            });
            if let Some(a) = new_access
                && let Some(m) = room.member(id)
                && m.access == a
            {
                room.send(0, Some(id), ServerMsg::Access { access: a });
            }
            out
        }
        ClientMsg::RemoveMember { member: id } => {
            if id == member.id {
                return vec![err(
                    "you can't remove yourself; make someone else producer first",
                )];
            }
            let out = change_members(server, room, |ms| {
                ms.members.retain(|m| m.id != id);
                Ok(())
            });
            room.send(
                0,
                Some(id),
                fatal("you were removed from this production; your copy stays on this computer"),
            );
            out
        }
        ClientMsg::NewLink { member: id } => {
            let out = change_members(server, room, |ms| {
                let m = ms
                    .members
                    .iter_mut()
                    .find(|m| m.id == id)
                    .ok_or("no such person")?;
                m.token = new_token();
                Ok(())
            });
            room.send(
                0,
                Some(id),
                fatal("your producer made you a new invite link; ask them for it"),
            );
            out
        }
    }
}

fn mail_msg(room: &Room) -> ServerMsg {
    ServerMsg::Mail {
        settings: room
            .mail
            .lock()
            .ok()
            .and_then(|m| m.as_ref().map(|m| m.view())),
    }
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn members_msg(server: &Server, room: &Room) -> ServerMsg {
    members_view(server, room, true)
}

fn members_view(server: &Server, room: &Room, producer: bool) -> ServerMsg {
    let members = room
        .members
        .lock()
        .map(|ms| {
            ms.members
                .iter()
                .map(|m| Member {
                    id: m.id,
                    name: m.name.clone(),
                    email: if producer {
                        m.email.clone()
                    } else {
                        String::new()
                    },
                    role: m.role.clone(),
                    access: m.access,
                    link: if producer {
                        server.link(&m.token)
                    } else {
                        String::new()
                    },
                    alerts: producer && m.alerts,
                    joined: m.joined.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    ServerMsg::Members { members }
}

fn change_members(
    server: &Server,
    room: &Room,
    f: impl FnOnce(&mut Members) -> Result<(), &'static str>,
) -> Vec<ServerMsg> {
    let result = {
        let Ok(mut ms) = room.members.lock() else {
            return vec![];
        };
        let before = serde_json::to_string(&*ms).unwrap_or_default();
        match f(&mut ms) {
            Ok(()) => match room.save_members(&ms) {
                Ok(()) => Ok(()),
                Err(e) => {
                    if let Ok(old) = serde_json::from_str(&before) {
                        *ms = old;
                    }
                    Err(e.to_string())
                }
            },
            Err(e) => Err(e.to_string()),
        }
    };
    match result {
        Ok(()) => vec![members_msg(server, room)],
        Err(e) => vec![err(e)],
    }
}

/// The Pre-Pro Suite project of a member token, for the phone view.
pub(crate) fn room_for(server: &Server, token: &str) -> Option<(Arc<Room>, String)> {
    server.find_token(token).map(|(r, m)| (r, m.name))
}

/// Names match ignoring case and extra spaces ("sam  lee" is "Sam Lee").
fn same_name(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    norm(a) == norm(b)
}

/// One entry per person: copies with the same name (from joining more than
/// one way in older versions) become one. The copy that signed in last
/// stays, keeping the most access any copy had.
fn merge_duplicates(ms: &mut Members) -> bool {
    let mut out: Vec<StoredMember> = Vec::new();
    let mut changed = false;
    for m in std::mem::take(&mut ms.members) {
        if let Some(keep) = out.iter_mut().find(|k| same_name(&k.name, &m.name)) {
            changed = true;
            let newer = m.joined.as_deref().unwrap_or("") > keep.joined.as_deref().unwrap_or("");
            let producer = keep.access.producer || m.access.producer;
            if newer {
                let email = if m.email.is_empty() {
                    keep.email.clone()
                } else {
                    m.email.clone()
                };
                *keep = StoredMember { email, ..m };
            } else if keep.email.is_empty() {
                keep.email = m.email;
            }
            if producer {
                keep.access = Access::FULL;
            }
        } else {
            out.push(m);
        }
    }
    ms.members = out;
    changed
}

/// Notes the first time someone signs in with their link in the app (not
/// just opening the phone view), so the producer's Team chart can tell "invited" from
/// "joined". Producers connected now get the new list.
pub(crate) fn mark_joined(server: &Server, room: &Room, id: Uuid) {
    if !room.member(id).is_some_and(|m| m.joined.is_none()) {
        return;
    }
    let msgs = change_members(server, room, |ms| {
        if let Some(m) = ms.members.iter_mut().find(|m| m.id == id) {
            m.joined = Some(chrono::Utc::now().to_rfc3339());
        }
        Ok(())
    });
    let producers: Vec<Uuid> = room
        .members
        .lock()
        .map(|ms| {
            ms.members
                .iter()
                .filter(|m| m.access.producer)
                .map(|m| m.id)
                .collect()
        })
        .unwrap_or_default();
    for msg in msgs {
        for p in &producers {
            room.send(0, Some(*p), msg.clone());
        }
    }
}

pub(crate) type ServerState = State<Arc<Server>>;
pub(crate) type TokenPath = UrlPath<String>;

#[derive(Deserialize)]
struct KnockRequest {
    project: Uuid,
    name: String,
}

/// Someone on the same network asks to join a production. The producer
/// sees their name and lets them in or not; the answer is picked up from
/// `/knock/{id}`.
async fn knock(
    State(server): State<Arc<Server>>,
    axum::Json(req): axum::Json<KnockRequest>,
) -> Response {
    use axum::http::StatusCode;
    if !server.cfg.knocks {
        return (
            StatusCode::FORBIDDEN,
            "this server doesn't take requests to join",
        )
            .into_response();
    }
    let name: String = req.name.trim().chars().take(60).collect();
    if name.is_empty() {
        return (StatusCode::BAD_REQUEST, "give your name").into_response();
    }
    let Some(room) = server
        .rooms
        .lock()
        .ok()
        .and_then(|r| r.get(&req.project).cloned())
    else {
        return (StatusCode::NOT_FOUND, "that production isn't here anymore").into_response();
    };
    let id = Uuid::new_v4();
    {
        let Ok(mut k) = room.knocks.lock() else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        k.retain(|k| k.at.elapsed() < KNOCK_TTL);
        if k.iter().filter(|k| k.answer.is_none()).count() >= MAX_WAITING {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                "too many people are waiting; try again in a minute",
            )
                .into_response();
        }
        k.push(Knock {
            id,
            name,
            at: std::time::Instant::now(),
            answer: None,
        });
    }
    room.send_knocks();
    axum::Json(serde_json::json!({ "id": id })).into_response()
}

/// People on the team who haven't joined from the app yet, so someone
/// asking to join can pick their own name instead of typing a new one.
async fn knock_names(
    State(server): State<Arc<Server>>,
    UrlPath(project): UrlPath<Uuid>,
) -> Response {
    if !server.cfg.knocks {
        return (
            axum::http::StatusCode::FORBIDDEN,
            "this server doesn't take requests to join",
        )
            .into_response();
    }
    let Some(room) = server
        .rooms
        .lock()
        .ok()
        .and_then(|r| r.get(&project).cloned())
    else {
        return (
            axum::http::StatusCode::NOT_FOUND,
            "that production isn't here anymore",
        )
            .into_response();
    };
    axum::Json(serde_json::json!({ "names": unclaimed_names(&room) })).into_response()
}

fn unclaimed_names(room: &Room) -> Vec<String> {
    let (joined, invited): (Vec<StoredMember>, Vec<StoredMember>) = room
        .members
        .lock()
        .map(|ms| ms.members.clone())
        .unwrap_or_default()
        .into_iter()
        .partition(|m| m.joined.is_some());
    let crew: Vec<String> = room
        .ws
        .lock()
        .map(|w| w.crew().into_iter().map(|c| c.name).collect())
        .unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for name in invited.into_iter().map(|m| m.name).chain(crew) {
        let name = name.trim().to_owned();
        if name.is_empty()
            || joined.iter().any(|m| same_name(&m.name, &name))
            || out.iter().any(|n| same_name(n, &name))
        {
            continue;
        }
        out.push(name);
    }
    out.sort_by_key(|n| n.to_lowercase());
    out.truncate(300);
    out
}

/// "waiting", "in" with their invite link, or "out".
async fn knock_status(State(server): State<Arc<Server>>, UrlPath(id): UrlPath<Uuid>) -> Response {
    let rooms: Vec<Arc<Room>> = server
        .rooms
        .lock()
        .map(|r| r.values().cloned().collect())
        .unwrap_or_default();
    for room in rooms {
        let Ok(mut k) = room.knocks.lock() else {
            continue;
        };
        let Some(i) = k.iter().position(|k| k.id == id) else {
            continue;
        };
        let body = match &k[i].answer {
            None => serde_json::json!({ "state": "waiting" }),
            Some(link) if link.is_empty() => serde_json::json!({ "state": "out" }),
            Some(link) => serde_json::json!({ "state": "in", "link": link }),
        };
        // An answer is picked up once.
        if k[i].answer.is_some() {
            k.remove(i);
        }
        return axum::Json(body).into_response();
    }
    (axum::http::StatusCode::NOT_FOUND, "no such request").into_response()
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    #[test]
    fn secrets_compare_by_content() {
        assert!(same_secret("abc123", "abc123"));
        assert!(!same_secret("abc123", "abc124"));
        assert!(!same_secret("abc", "abc123"));
    }

    #[test]
    fn wrong_setup_codes_lock_the_door() {
        let dir = tempfile::tempdir().unwrap();
        let server = Server::open(ServerConfig {
            data_dir: dir.path().to_path_buf(),
            public_url: "http://127.0.0.1:1".into(),
            name: "Test".into(),
            setup_code: Some("right-code".into()),
            alert_quiet: ServerConfig::ALERT_QUIET,
            knocks: false,
        })
        .unwrap();
        let ws = Workspace::create(dir.path().join("p"), "Film").unwrap();
        let manifest = ws.project().manifest().clone();
        for _ in 0..SETUP_TRIES {
            let e = server
                .create_project("guess", "Jo", "", &manifest)
                .unwrap_err();
            assert!(e.contains("isn't right"), "{e}");
        }
        // Even the right code waits once there were too many wrong ones.
        let e = server
            .create_project("right-code", "Jo", "", &manifest)
            .unwrap_err();
        assert!(e.contains("too many"), "{e}");
    }
}
