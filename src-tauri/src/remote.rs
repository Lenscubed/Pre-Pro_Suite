//! Server sync in the app: hosting from this computer, connecting to a
//! production's own server (Docker or a rented machine), joining from an
//! invite link, and managing the crew list. The protocol and server live in
//! `prepro_sync`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use prepro_core::{Access, ProjectSummary, ServerLink, Uuid, Workspace, device};
use prepro_sync::client::{self, Host};
use prepro_sync::net::{lan_ip, parse_link, tailscale_ip};
use prepro_sync::{
    ClientEvent, ClientHandle, ClientMsg, Connection, MailSettings, MailView, Member, Present,
    Server, ServerConfig,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{AppState, CmdResult, UNAVAILABLE, with_ws};

/// Port for "Host from this computer".
pub const HOST_PORT: u16 = 7878;

/// What the app shows about server sync.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ServerStatus {
    /// The server address, when this project syncs through a server.
    pub url: Option<String>,
    pub connected: bool,
    pub server_name: String,
    pub my_name: String,
    pub access: Option<Access>,
    pub access_text: String,
    pub people: Vec<Present>,
    /// The crew list, for the producer.
    pub members: Vec<Member>,
    pub problem: Option<String>,
    /// The email account alerts go out from, for the producer.
    pub mail: Option<MailView>,
    /// How the last test email went.
    pub mail_result: Option<(bool, String)>,
    /// Set while this computer hosts the server.
    pub hosting: Option<Hosting>,
    /// People on the same Wi-Fi asking to join, for the producer.
    pub knocks: Vec<prepro_sync::protocol::KnockView>,
    /// Disconnected on purpose: the link is kept for Reconnect.
    pub paused: bool,
    /// The server stopped this link (removed, or given a new one).
    pub rejected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Hosting {
    /// The address others on the same network use.
    pub address: String,
    pub setup_code: String,
    /// The same server through Tailscale (`http://100.x.y.z:7878`), when
    /// Tailscale is running here: for crew in other places.
    pub tailscale: Option<String>,
}

struct Running {
    client: ClientHandle,
    /// The embedded server, when hosting. Dropping the sender stops it.
    _server_stop: Option<tokio::sync::oneshot::Sender<()>>,
}

/// Server sync for the open project.
pub(crate) struct RemoteState {
    rt: tokio::runtime::Runtime,
    running: Mutex<Option<Running>>,
    status: Arc<Mutex<ServerStatus>>,
    /// The same-Wi-Fi announcement while hosting.
    advert: Mutex<Option<crate::lan::Advert>>,
}

impl Default for RemoteState {
    fn default() -> Self {
        Self {
            rt: tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .thread_name("prepro-sync")
                .build()
                .expect("the sync runtime starts"),
            running: Mutex::new(None),
            status: Arc::new(Mutex::new(ServerStatus::default())),
            advert: Mutex::new(None),
        }
    }
}

/// The client's way into the app.
struct AppHost {
    app: AppHandle,
    status: Arc<Mutex<ServerStatus>>,
}

impl Host for AppHost {
    fn with_ws<R>(&self, f: impl FnOnce(&mut Workspace) -> R) -> Option<R> {
        let state = self.app.state::<AppState>();
        let mut guard = state.ws.lock().ok()?;
        guard.as_mut().map(f)
    }

    fn event(&self, e: ClientEvent) {
        let mut remote_change = None;
        if let Ok(mut s) = self.status.lock() {
            match e {
                ClientEvent::Connected {
                    name,
                    access,
                    server,
                } => {
                    s.connected = true;
                    s.rejected = false;
                    s.paused = false;
                    s.my_name = name;
                    s.access_text = access.describe();
                    s.access = Some(access);
                    s.server_name = server;
                    s.problem = None;
                    remote_change = Some((Vec::new(), true));
                }
                ClientEvent::Applied(a) => {
                    remote_change = Some((
                        a.changed.iter().map(|d| d.to_string()).collect(),
                        a.manifest,
                    ));
                }
                ClientEvent::Access(a) => {
                    s.access_text = a.describe();
                    s.access = Some(a);
                    remote_change = Some((Vec::new(), true));
                }
                ClientEvent::Presence(p) => s.people = p,
                ClientEvent::Cursor { doc, data } => {
                    // Straight to the editor; nothing to keep.
                    let _ = self.app.emit(
                        "remote-cursor",
                        serde_json::json!({ "doc": doc.to_string(), "data": data }),
                    );
                    return;
                }
                ClientEvent::Members(m) => s.members = m,
                ClientEvent::Knocks(k) => s.knocks = k,
                ClientEvent::Mail(m) => s.mail = m,
                ClientEvent::MailSent { ok, message } => s.mail_result = Some((ok, message)),
                ClientEvent::Denied(reason) => s.problem = Some(reason),
                ClientEvent::Error(reason) => {
                    if reason != "resync" {
                        s.problem = Some(reason);
                    }
                }
                ClientEvent::Rejected(reason) => {
                    // Their copy keeps its limits (saved with the device
                    // settings); it never turns into the producer's copy.
                    s.connected = false;
                    s.rejected = true;
                    s.people.clear();
                    s.problem = Some(reason);
                }
                ClientEvent::Disconnected => {
                    s.connected = false;
                    s.people.clear();
                }
            }
        }
        if let Some((docs, manifest)) = remote_change {
            let _ = self.app.emit(
                "remote-change",
                serde_json::json!({ "docs": docs, "manifest": manifest }),
            );
        }
        let _ = self.app.emit("sync-status", ());
    }
}

fn status_now(remote: &RemoteState) -> ServerStatus {
    remote.status.lock().map(|s| s.clone()).unwrap_or_default()
}

impl RemoteState {
    pub(crate) fn stop(&self) {
        if let Ok(mut r) = self.running.lock() {
            *r = None;
        }
        if let Ok(mut a) = self.advert.lock() {
            *a = None;
        }
        if let Ok(mut s) = self.status.lock() {
            *s = ServerStatus::default();
        }
    }

    /// Starts the embedded server for this project, if it isn't running.
    fn start_host(
        &self,
        ws: &Workspace,
    ) -> Result<(String, tokio::sync::oneshot::Sender<()>, Arc<Server>), String> {
        let ip = lan_ip().map_or("localhost".to_string(), |i| i.to_string());
        let address = format!("http://{ip}:{HOST_PORT}");
        let server = Server::open(ServerConfig {
            data_dir: ws.project().root().join(device::DEVICE_DIR).join("host"),
            public_url: address.clone(),
            name: "the producer's computer".into(),
            setup_code: None,
            alert_quiet: ServerConfig::ALERT_QUIET,
            knocks: true,
        })
        .map_err(|e| e.to_string())?;
        let busy = |e: std::io::Error| {
            format!(
                "couldn't open port {HOST_PORT} on this computer ({e}); is another copy of the app hosting already?"
            )
        };
        let std_listener = std::net::TcpListener::bind(("0.0.0.0", HOST_PORT)).map_err(busy)?;
        std_listener.set_nonblocking(true).map_err(busy)?;
        let listener = {
            let _in_rt = self.rt.enter();
            tokio::net::TcpListener::from_std(std_listener).map_err(busy)?
        };
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        self.rt.spawn(server.clone().serve(listener, async {
            let _ = rx.await;
        }));
        // Let computers on the same Wi-Fi find it. Hosting works without.
        if let Some(ip) = lan_ip() {
            let m = ws.project().manifest();
            let advert = crate::lan::announce(ip, HOST_PORT, &m.id.to_string(), &m.title);
            if let (Ok(a), Ok(mut slot)) = (advert, self.advert.lock()) {
                *slot = Some(a);
            }
        }
        Ok((address, tx, server))
    }

    /// Connects (or reconnects) with the saved settings of the open project.
    pub(crate) fn resume(&self, app: &AppHandle, ws: &Workspace) {
        self.stop();
        let Ok(settings) = device::load(ws.project().root()) else {
            return;
        };
        let Some(link) = settings.server.clone() else {
            return;
        };
        if settings.paused {
            if let Ok(mut s) = self.status.lock() {
                s.url = Some(link.url.clone());
                s.paused = true;
                s.access = ws.access();
                s.access_text = ws.access().map(|a| a.describe()).unwrap_or_default();
            }
            return;
        }
        let mut server_stop = None;
        if settings.hosting {
            match self.start_host(ws) {
                Ok((address, tx, server)) => {
                    server_stop = Some(tx);
                    if let Ok(mut s) = self.status.lock() {
                        s.hosting = Some(Hosting {
                            address,
                            setup_code: server.setup_code().to_owned(),
                            tailscale: tailscale_ip().map(|ip| format!("http://{ip}:{HOST_PORT}")),
                        });
                    }
                }
                Err(e) => {
                    if let Ok(mut s) = self.status.lock() {
                        s.problem = Some(e);
                    }
                }
            }
        }
        self.start_client(app, settings.id, link, server_stop);
    }

    fn start_client(
        &self,
        app: &AppHandle,
        device: Uuid,
        link: ServerLink,
        server_stop: Option<tokio::sync::oneshot::Sender<()>>,
    ) {
        if let Ok(mut s) = self.status.lock() {
            s.url = Some(link.url.clone());
        }
        let host = Arc::new(AppHost {
            app: app.clone(),
            status: self.status.clone(),
        });
        let client = client::connect(
            self.rt.handle(),
            Connection {
                url: link.url,
                token: link.token,
                device,
            },
            host,
        );
        if let Ok(mut r) = self.running.lock() {
            *r = Some(Running {
                client,
                _server_stop: server_stop,
            });
        }
    }

    /// Tells the sync server you changed your name, when connected under
    /// another one.
    pub(crate) fn rename_me(&self, name: &str) {
        let known = self
            .status
            .lock()
            .map(|s| s.my_name.clone())
            .unwrap_or_default();
        if known.is_empty() || known == name {
            return;
        }
        if self
            .send(ClientMsg::Rename {
                name: name.to_owned(),
            })
            .is_ok()
            && let Ok(mut s) = self.status.lock()
        {
            s.my_name = name.to_owned();
        }
    }

    pub(crate) fn send_msg(&self, msg: ClientMsg) -> CmdResult<()> {
        self.send(msg)
    }

    fn send(&self, msg: ClientMsg) -> CmdResult<()> {
        let r = self.running.lock().map_err(|_| UNAVAILABLE)?;
        let running = r
            .as_ref()
            .ok_or("this production isn't connected to a sync server")?;
        running.client.send(msg);
        Ok(())
    }
}

fn save_link(ws: &Workspace, link: Option<ServerLink>, hosting: bool) -> CmdResult<Uuid> {
    let root = ws.project().root().to_path_buf();
    let mut settings = device::load(&root).map_err(|e| e.to_string())?;
    settings.server = link;
    settings.hosting = hosting;
    settings.paused = false;
    if settings.server.is_some() {
        // One way of syncing at a time.
        settings.shared_folder = None;
    }
    device::save(&root, &settings).map_err(|e| e.to_string())?;
    Ok(settings.id)
}

/// Stops shared-folder sync, since server sync replaces it.
fn stop_folder(state: &State<'_, AppState>) -> CmdResult<()> {
    let mut folder = state.folder.lock().map_err(|_| UNAVAILABLE)?;
    folder.stop();
    Ok(())
}

fn manifest_of(state: &State<'_, AppState>) -> CmdResult<prepro_core::Manifest> {
    with_ws(state, |ws| Ok(ws.project().manifest().clone()))
}

#[tauri::command]
pub(crate) fn server_status(state: State<AppState>) -> ServerStatus {
    status_now(&state.remote)
}

/// "Host from this computer": runs the sync server inside the app and
/// connects to it as the producer.
/// Runs a future on the sync runtime and waits for it from a command.
async fn on_rt<T: Send + 'static>(
    state: &State<'_, AppState>,
    fut: impl std::future::Future<Output = Result<T, String>> + Send + 'static,
) -> Result<T, String> {
    state
        .remote
        .rt
        .spawn(fut)
        .await
        .map_err(|_| "the sync task stopped".to_string())?
}

#[tauri::command]
pub(crate) async fn host_here(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    email: String,
) -> CmdResult<ServerStatus> {
    stop_folder(&state)?;
    state.remote.stop();
    let (address, tx, server) = {
        let guard = state.ws.lock().map_err(|_| UNAVAILABLE)?;
        let ws = guard.as_ref().ok_or("no project is open")?;
        state.remote.start_host(ws)?
    };
    let manifest = manifest_of(&state)?;
    let local = format!("http://127.0.0.1:{HOST_PORT}");
    let created = {
        let (local, code, manifest) = (
            local.clone(),
            server.setup_code().to_owned(),
            manifest.clone(),
        );
        on_rt(&state, async move {
            client::create_on_server(&local, &code, &name, &email, &manifest).await
        })
        .await
    };
    let token = match created {
        Ok((token, _)) => token,
        // Already hosted here before: sign in as the first producer.
        Err(_) => server
            .producer_token(manifest.id)
            .ok_or("this computer already hosts the production, but its producer is missing")?,
    };
    let device = with_ws(&state, |ws| {
        save_link(
            ws,
            Some(ServerLink {
                url: local.clone(),
                token: token.clone(),
            }),
            true,
        )
        .map_err(prepro_core::Error::Invalid)
    })?;
    if let Ok(mut s) = state.remote.status.lock() {
        s.hosting = Some(Hosting {
            address,
            setup_code: server.setup_code().to_owned(),
            tailscale: tailscale_ip().map(|ip| format!("http://{ip}:{HOST_PORT}")),
        });
    }
    state
        .remote
        .start_client(&app, device, ServerLink { url: local, token }, Some(tx));
    Ok(status_now(&state.remote))
}

/// Puts the open production on a sync server the production runs itself
/// (Docker, a home server, a rented machine).
#[tauri::command]
pub(crate) async fn connect_server(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    setup_code: String,
    name: String,
    email: String,
) -> CmdResult<ServerStatus> {
    let url = url.trim().trim_end_matches('/').to_owned();
    let url = if url.starts_with("http://") || url.starts_with("https://") {
        url
    } else {
        format!("https://{url}")
    };
    let manifest = manifest_of(&state)?;
    let (token, _) = {
        let url = url.clone();
        on_rt(&state, async move {
            client::create_on_server(&url, &setup_code, &name, &email, &manifest).await
        })
        .await?
    };
    stop_folder(&state)?;
    state.remote.stop();
    let link = ServerLink { url, token };
    let device = with_ws(&state, |ws| {
        save_link(ws, Some(link.clone()), false).map_err(prepro_core::Error::Invalid)
    })?;
    state.remote.start_client(&app, device, link, None);
    Ok(status_now(&state.remote))
}

/// Stops server sync on this computer. The server and everyone else carry
/// on. The producer (or whoever hosts) goes back to a private copy; crew
/// keep their link and their limits, paused until they choose Reconnect.
#[tauri::command]
pub(crate) fn stop_server_sync(app: AppHandle, state: State<AppState>) -> CmdResult<ServerStatus> {
    let hosting = status_now(&state.remote).hosting.is_some();
    state.remote.stop();
    with_ws(&state, |ws| {
        let crew = !hosting && ws.access().is_some_and(|a| !a.producer);
        if crew {
            let root = ws.project().root().to_path_buf();
            let mut settings = device::load(&root)?;
            settings.paused = true;
            device::save(&root, &settings)?;
        } else {
            save_link(ws, None, false).map_err(prepro_core::Error::Invalid)?;
            ws.set_sync_enabled(false);
            ws.set_access(None);
        }
        Ok(())
    })?;
    resume_open(&app, &state)?;
    Ok(status_now(&state.remote))
}

/// Signs in again after Disconnect, or after the server stopped the link.
#[tauri::command]
pub(crate) fn reconnect_server(app: AppHandle, state: State<AppState>) -> CmdResult<ServerStatus> {
    with_ws(&state, |ws| {
        let root = ws.project().root().to_path_buf();
        let mut settings = device::load(&root)?;
        settings.paused = false;
        device::save(&root, &settings)
    })?;
    resume_open(&app, &state)?;
    Ok(status_now(&state.remote))
}

/// Crew only: forgets the invite link and makes this copy their own. Their
/// changes no longer reach the production, and theirs no longer arrive.
#[tauri::command]
pub(crate) fn leave_production(state: State<AppState>) -> CmdResult<ServerStatus> {
    state.remote.stop();
    with_ws(&state, |ws| {
        save_link(ws, None, false).map_err(prepro_core::Error::Invalid)?;
        ws.set_sync_enabled(false);
        ws.set_access(None);
        Ok(())
    })?;
    Ok(status_now(&state.remote))
}

fn resume_open(app: &AppHandle, state: &State<AppState>) -> CmdResult<()> {
    let guard = state.ws.lock().map_err(|_| UNAVAILABLE)?;
    if let Some(ws) = guard.as_ref() {
        state.remote.resume(app, ws);
    }
    Ok(())
}

/// What an invite link leads to, before joining.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct InviteInfo {
    pub production: String,
    pub name: String,
    pub access: String,
    pub server: String,
}

#[tauri::command]
pub(crate) async fn check_invite(
    state: State<'_, AppState>,
    link: String,
) -> CmdResult<InviteInfo> {
    let (url, token) = parse_link(&link)?;
    let (manifest, name, access, server) =
        on_rt(&state, async move { client::peek(&url, &token).await }).await?;
    Ok(InviteInfo {
        production: manifest.title,
        name,
        access: access.describe(),
        server,
    })
}

/// Makes a local copy of the production behind an invite link and syncs it.
#[tauri::command]
pub(crate) async fn join_with_link(
    app: AppHandle,
    state: State<'_, AppState>,
    link: String,
    path: String,
) -> CmdResult<ProjectSummary> {
    let (url, token) = parse_link(&link)?;
    let (manifest, _, access, _) = {
        let (url, token) = (url.clone(), token.clone());
        on_rt(&state, async move { client::peek(&url, &token).await }).await?
    };
    // An earlier copy of the same production is opened, not copied again,
    // also when the person picked that copy's own folder.
    let picked = std::path::Path::new(&path);
    let manifest_in = |p: &std::path::Path| p.join(prepro_core::project::MANIFEST_FILE).is_file();
    let path = match picked.parent() {
        Some(up) if !manifest_in(picked) && manifest_in(up) => up.to_path_buf(),
        _ => picked.to_path_buf(),
    };
    let mut ws =
        Workspace::open_or_create_from_manifest(&path, &manifest).map_err(|e| e.to_string())?;
    ws.set_access(Some(access));
    save_link(&ws, Some(ServerLink { url, token }), false)?;
    // Opening it picks up the saved link and starts syncing.
    crate::set_open(&app, &state, Some(ws))?;
    // Give the first catch-up a moment so Home doesn't open empty.
    for _ in 0..30 {
        if status_now(&state.remote).connected {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    with_ws(&state, |ws| ws.summary())
}

/// Tells others which screen this person is on.
#[tauri::command]
pub(crate) fn set_place(state: State<AppState>, place: String) {
    let _ = state.remote.send(ClientMsg::Presence { place });
}

/// The editor's cursor, as a base64 Yjs awareness update, for everyone
/// else on the server. Dropped while offline.
#[tauri::command]
pub(crate) fn send_cursor(state: State<AppState>, doc: String, data: String) {
    if let Ok(doc) = doc.parse() {
        let _ = state.remote.send(ClientMsg::Cursor { doc, data });
    }
}

async fn members_after(state: &State<'_, AppState>, msg: ClientMsg) -> CmdResult<Vec<Member>> {
    // Forget the last refusal first: it used to stay, so every later change
    // (removing someone, say) was answered with that old error at once.
    if let Ok(mut s) = state.remote.status.lock() {
        s.problem = None;
    }
    let before = status_now(&state.remote).members;
    state.remote.send(msg)?;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let s = status_now(&state.remote);
        if s.members != before {
            return Ok(s.members);
        }
        if let Some(p) = s.problem.filter(|p| {
            p.contains("producer")
                || p.contains("person")
                || p.contains("name")
                || p.contains("invited")
        }) {
            return Err(p);
        }
    }
    Ok(status_now(&state.remote).members)
}

#[tauri::command]
pub(crate) async fn members(state: State<'_, AppState>) -> CmdResult<Vec<Member>> {
    state.remote.send(ClientMsg::Members)?;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let s = status_now(&state.remote);
        if !s.members.is_empty() {
            return Ok(s.members);
        }
    }
    Ok(status_now(&state.remote).members)
}

#[tauri::command]
pub(crate) async fn invite(
    state: State<'_, AppState>,
    name: String,
    email: String,
    role: String,
    access: Option<Access>,
) -> CmdResult<Vec<Member>> {
    members_after(
        &state,
        ClientMsg::Invite {
            name,
            email,
            role,
            access,
        },
    )
    .await
}

#[tauri::command]
pub(crate) async fn update_member(
    state: State<'_, AppState>,
    member: String,
    role: Option<String>,
    access: Option<Access>,
    alerts: Option<bool>,
    email: Option<String>,
) -> CmdResult<Vec<Member>> {
    let member = Uuid::parse_str(&member).map_err(|_| "not a valid id")?;
    members_after(
        &state,
        ClientMsg::UpdateMember {
            member,
            name: None,
            email,
            role,
            access,
            alerts,
        },
    )
    .await
}

#[tauri::command]
pub(crate) async fn remove_member(
    state: State<'_, AppState>,
    member: String,
) -> CmdResult<Vec<Member>> {
    let member = Uuid::parse_str(&member).map_err(|_| "not a valid id")?;
    members_after(&state, ClientMsg::RemoveMember { member }).await
}

#[tauri::command]
pub(crate) async fn new_link(state: State<'_, AppState>, member: String) -> CmdResult<Vec<Member>> {
    let member = Uuid::parse_str(&member).map_err(|_| "not a valid id")?;
    members_after(&state, ClientMsg::NewLink { member }).await
}

#[tauri::command]
pub(crate) async fn get_mail(state: State<'_, AppState>) -> CmdResult<Option<MailView>> {
    state.remote.send(ClientMsg::GetMail)?;
    tokio::time::sleep(Duration::from_millis(400)).await;
    Ok(status_now(&state.remote).mail)
}

/// Saves the email account alerts go out from. `None` turns alerts off.
#[tauri::command]
pub(crate) async fn set_mail(
    state: State<'_, AppState>,
    settings: Option<MailSettings>,
) -> CmdResult<Option<MailView>> {
    let before = status_now(&state.remote).mail;
    state.remote.send(ClientMsg::SetMail { settings })?;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let now = status_now(&state.remote).mail;
        if now != before {
            return Ok(now);
        }
    }
    Ok(status_now(&state.remote).mail)
}

/// Emails someone their invite link and waits up to half a minute.
#[tauri::command]
pub(crate) async fn send_invite(state: State<'_, AppState>, member: String) -> CmdResult<String> {
    let member = member
        .parse()
        .map_err(|_| "that person isn't on the list")?;
    if let Ok(mut s) = state.remote.status.lock() {
        s.mail_result = None;
    }
    state.remote.send(ClientMsg::SendInvite { member })?;
    for _ in 0..300 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if let Some((ok, message)) = status_now(&state.remote).mail_result {
            return if ok { Ok(message) } else { Err(message) };
        }
    }
    Err("the email server didn't answer in time".into())
}

/// Sends a test email and waits up to half a minute for the result.
#[tauri::command]
pub(crate) async fn test_mail(state: State<'_, AppState>, to: String) -> CmdResult<String> {
    if let Ok(mut s) = state.remote.status.lock() {
        s.mail_result = None;
    }
    state.remote.send(ClientMsg::TestMail { to })?;
    for _ in 0..300 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if let Some((ok, message)) = status_now(&state.remote).mail_result {
            return if ok { Ok(message) } else { Err(message) };
        }
    }
    Err("the email server didn't answer in time".into())
}
