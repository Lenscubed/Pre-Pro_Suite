//! End to end: a real server on a local port, two app clients, invites,
//! access checks and the phone view.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use prepro_core::{Access, Workspace};
use prepro_sync::client::{self, Host};
use prepro_sync::net::parse_link;
use prepro_sync::{ClientEvent, ClientMsg, Connection, Server, ServerConfig};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct TestHost {
    ws: Mutex<Option<Workspace>>,
    events: Mutex<Vec<ClientEvent>>,
}

impl TestHost {
    fn new(ws: Workspace) -> Arc<Self> {
        Arc::new(Self {
            ws: Mutex::new(Some(ws)),
            events: Mutex::new(Vec::new()),
        })
    }
    fn ws<R>(&self, f: impl FnOnce(&mut Workspace) -> R) -> R {
        f(self.ws.lock().unwrap().as_mut().unwrap())
    }
    fn events(&self) -> Vec<ClientEvent> {
        self.events.lock().unwrap().clone()
    }
}

impl Host for TestHost {
    fn with_ws<R>(&self, f: impl FnOnce(&mut Workspace) -> R) -> Option<R> {
        self.ws.lock().ok()?.as_mut().map(f)
    }
    fn event(&self, e: ClientEvent) {
        self.events.lock().unwrap().push(e);
    }
}

async fn until(what: &str, mut f: impl FnMut() -> bool) {
    for _ in 0..200 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("timed out waiting for: {what}");
}

async fn http_get(addr: std::net::SocketAddr, path: &str) -> String {
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn producer_and_crew_sync_through_a_server() {
    let dir = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let url = format!("http://{addr}");
    let server = Server::open(ServerConfig {
        data_dir: dir.path().join("server"),
        public_url: url.clone(),
        name: "Test server".into(),
        setup_code: Some("letmein".into()),
    })
    .unwrap();
    tokio::spawn(server.clone().serve(listener, std::future::pending()));

    // The producer puts the project on the server.
    let mut a_ws = Workspace::create(dir.path().join("a"), "The Long Night").unwrap();
    a_ws.add_element("props", "Revolver", "").unwrap();
    let manifest = a_ws.project().manifest().clone();
    assert!(
        client::create_on_server(&url, "wrong", "Jo", "", &manifest)
            .await
            .is_err(),
        "a wrong setup code is refused"
    );
    let (a_token, a_link) =
        client::create_on_server(&url, "letmein", "Jo", "jo@example.com", &manifest)
            .await
            .unwrap();
    assert!(a_link.starts_with(&url));
    let a = TestHost::new(a_ws);
    let rt = tokio::runtime::Handle::current();
    let a_client = client::connect(
        &rt,
        Connection {
            url: url.clone(),
            token: a_token,
            device: prepro_core::Uuid::new_v4(),
        },
        a.clone(),
    );
    until("producer connects", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Connected { access, .. } if access.producer))
    })
    .await;

    // The producer invites a 1st AD who may only change the schedule.
    a_client.send(ClientMsg::Invite {
        name: "Ana Ruiz".into(),
        email: String::new(),
        access: Access {
            schedule: true,
            ..Default::default()
        },
    });
    until("invite made", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Members(m) if m.len() == 2))
    })
    .await;
    let link = a
        .events()
        .iter()
        .find_map(|e| match e {
            ClientEvent::Members(m) => m
                .iter()
                .find(|m| m.name == "Ana Ruiz")
                .map(|m| m.link.clone()),
            _ => None,
        })
        .unwrap();
    let (base, b_token) = parse_link(&link).unwrap();
    assert_eq!(base, url);

    // Ana joins from the link.
    let (m, name, access, server_name) = client::peek(&base, &b_token).await.unwrap();
    assert_eq!(
        (name.as_str(), server_name.as_str()),
        ("Ana Ruiz", "Test server")
    );
    assert!(access.schedule && !access.breakdown);
    let b = TestHost::new(Workspace::create_from_manifest(dir.path().join("b"), &m).unwrap());
    let _b_client = client::connect(
        &rt,
        Connection {
            url: base,
            token: b_token.clone(),
            device: prepro_core::Uuid::new_v4(),
        },
        b.clone(),
    );
    until("Ana gets the catalog", || b.ws(|w| w.elements().len() == 1)).await;

    // Her schedule change reaches the producer; a breakdown change is refused
    // on her computer before it goes anywhere.
    b.ws(|w| w.add_shoot_day("2027-01-04")).unwrap();
    until("producer sees the day", || {
        a.ws(|w| w.board().days.len() == 1)
    })
    .await;
    let refused = b.ws(|w| w.add_element("props", "Teapot", ""));
    assert!(matches!(refused, Err(prepro_core::Error::ReadOnly(_))));

    // Even a client that ignores its limits can't sneak a change in: the
    // server refuses it and hands back its own copy.
    b.ws(|w| {
        w.set_access(None);
        w.add_element("props", "Teapot", "").unwrap();
    });
    until("server refuses", || {
        b.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Denied(_)))
    })
    .await;
    until("Ana's copy is put back", || {
        b.ws(|w| w.elements().len() == 1)
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(a.ws(|w| w.elements().len()), 1, "the producer never got it");

    // Offline edits on the producer's side go up after a reconnect.
    drop(a_client);
    a.ws(|w| w.add_element("props", "Pocket watch", ""))
        .unwrap();
    let a_token2 = {
        // Reconnect with the same token (from the members list).
        a.events()
            .iter()
            .find_map(|e| match e {
                ClientEvent::Members(m) => {
                    m.iter().find(|m| m.name == "Jo").map(|m| m.link.clone())
                }
                _ => None,
            })
            .map(|l| parse_link(&l).unwrap().1)
            .unwrap()
    };
    let _a2 = client::connect(
        &rt,
        Connection {
            url: url.clone(),
            token: a_token2,
            device: prepro_core::Uuid::new_v4(),
        },
        a.clone(),
    );
    until("Ana gets the offline edit", || {
        b.ws(|w| w.elements().len() == 2)
    })
    .await;

    // The phone view shows the call sheet to anyone with a link.
    let page = http_get(addr, &format!("/join/{b_token}")).await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(page.contains("Content-Security-Policy") || page.contains("content-security-policy"));
    let data = http_get(addr, &format!("/api/phone/{b_token}")).await;
    assert!(data.contains("\"production\":\"The Long Night\""), "{data}");
    assert!(data.contains("\"day_number\":1"), "{data}");
    let bad = http_get(addr, "/api/phone/nonsense").await;
    assert!(bad.starts_with("HTTP/1.1 404"));
}
