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

/// A tiny mail server that accepts everything and keeps what it got.
async fn fake_smtp() -> (u16, Arc<Mutex<Vec<String>>>) {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let got = Arc::new(Mutex::new(Vec::new()));
    let keep = got.clone();
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = listener.accept().await else {
                return;
            };
            let keep = keep.clone();
            tokio::spawn(async move {
                let (r, mut w) = s.into_split();
                let mut lines = BufReader::new(r).lines();
                w.write_all(b"220 fake ESMTP\r\n").await.unwrap();
                let mut data = false;
                let mut mail = String::new();
                while let Ok(Some(line)) = lines.next_line().await {
                    if data {
                        if line == "." {
                            data = false;
                            keep.lock().unwrap().push(std::mem::take(&mut mail));
                            w.write_all(b"250 ok\r\n").await.unwrap();
                        } else {
                            mail.push_str(&line);
                            mail.push('\n');
                        }
                        continue;
                    }
                    let up = line.to_uppercase();
                    let reply: &[u8] = if up.starts_with("EHLO") {
                        b"250-fake\r\n250 8BITMIME\r\n"
                    } else if up.starts_with("DATA") {
                        data = true;
                        b"354 go\r\n"
                    } else if up.starts_with("QUIT") {
                        w.write_all(b"221 bye\r\n").await.unwrap();
                        return;
                    } else {
                        if up.starts_with("RCPT") {
                            mail.push_str(&line);
                            mail.push('\n');
                        }
                        b"250 ok\r\n"
                    };
                    w.write_all(reply).await.unwrap();
                }
            });
        }
    });
    (port, got)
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
        alert_quiet: std::time::Duration::from_millis(300),
        knocks: true,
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

    // The producer invites a 2nd AD by role; the role alone means she may
    // only change the schedule.
    a_client.send(ClientMsg::Invite {
        name: "Ana Ruiz".into(),
        email: String::new(),
        role: "2nd assistant director".into(),
        access: None,
    });
    until("invite made", || {
        a.events().iter().any(|e| {
            matches!(e, ClientEvent::Members(m) if m.len() == 2
                && m[1].role == "2nd assistant director"
                && m[1].access == Access { schedule: true, ..Default::default() })
        })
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

    // Alerts go out through a mail server the production chooses.
    let (smtp_port, mails) = fake_smtp().await;
    a_client.send(ClientMsg::SetMail {
        settings: Some(prepro_sync::MailSettings {
            host: "127.0.0.1".into(),
            port: smtp_port,
            security: "none".into(),
            username: String::new(),
            password: String::new(),
            from: "office@example.com".into(),
        }),
    });
    until("mail saved", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Mail(Some(m)) if m.port == smtp_port))
    })
    .await;
    a_client.send(ClientMsg::TestMail {
        to: "jo@example.com".into(),
    });
    until("test mail", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::MailSent { ok: true, .. }))
    })
    .await;
    assert_eq!(mails.lock().unwrap().len(), 1);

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

    // Live cursors are passed along to everyone else, never echoed back.
    let doc = prepro_core::Uuid::new_v4();
    a_client.send(ClientMsg::Cursor {
        doc,
        data: "AQID".into(),
    });
    until("Ana sees the producer's cursor", || {
        b.events().iter().any(
            |e| matches!(e, ClientEvent::Cursor { doc: d, data } if *d == doc && data == "AQID"),
        )
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        !a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Cursor { .. })),
        "the sender doesn't get its own cursor back"
    );

    // Her schedule change reaches the producer; a breakdown change is refused
    // on her computer before it goes anywhere.
    b.ws(|w| w.add_shoot_day("2027-01-04")).unwrap();
    until("producer sees the day", || {
        a.ws(|w| w.board().days.len() == 1)
    })
    .await;
    // The producer gets one alert once things go quiet; Ana made the
    // change, so she doesn't.
    until("alert sent", || mails.lock().unwrap().len() == 2).await;
    // Undo quoted-printable line wrapping.
    let alert = mails.lock().unwrap()[1].replace("=\n", "");
    assert!(alert.contains("RCPT TO:<jo@example.com>"), "{alert}");
    assert!(alert.contains("the schedule changed"), "{alert}");
    assert!(alert.contains("by Ana Ruiz"), "{alert}");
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
    // Nothing sent out yet, so no call sheet shows.
    assert!(data.contains("\"sheet\":null"), "{data}");
    let bad = http_get(addr, "/api/phone/nonsense").await;
    assert!(bad.starts_with("HTTP/1.1 404"));

    // Sending out: the phone shows the frozen copy, not later edits, and
    // the producer sees who opened it. (Sending was an advanced tool before
    // 0.4; an old setting naming it is dropped.)
    a.ws(|w| {
        w.set_pro(prepro_core::ProTools {
            enabled: true,
            features: vec!["publish_call_sheets".into()],
            ..Default::default()
        })
    })
    .unwrap();
    assert!(a.ws(|w| w.project().manifest().pro.features.is_empty()));
    let day = a.ws(|w| w.board().days[0].id);
    let times = |call: &str| prepro_core::CallTimesPatch {
        crew_call: Some(call.into()),
        ..Default::default()
    };
    a.ws(|w| w.update_call_times(day, &times("7am"))).unwrap();
    a.ws(|w| w.publish_call_sheet(day, "Jo")).unwrap();
    a.ws(|w| w.update_call_times(day, &times("9am"))).unwrap();
    let mut data = String::new();
    for _ in 0..100 {
        data = http_get(addr, &format!("/api/phone/{b_token}")).await;
        if data.contains("\"published\":{\"version\":1") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(data.contains("\"published\":{\"version\":1"), "{data}");
    assert!(data.contains("\"crew_call\":\"7am\""), "{data}");
    assert!(data.contains("\"day_number\":1"), "{data}");
    until("producer sees Ana opened it", || {
        a.ws(|w| {
            w.call_sheet_publishing(day).unwrap().versions[0]
                .opened
                .iter()
                .any(|o| o.name == "Ana Ruiz")
        })
    })
    .await;

    // Ana attaches a reference picture; the producer gets the list and,
    // through the server, the picture itself.
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    b.ws(|w| w.add_reference_image("location:KITCHEN", &png, "k.png", "Ana Ruiz"))
        .unwrap();
    until("producer gets the picture", || {
        a.ws(|w| {
            let pics = w.reference_images(None);
            pics.len() == 1 && pics[0].available
        })
    })
    .await;
    let blob = a.ws(|w| w.reference_images(None)[0].blob.clone());
    assert_eq!(a.ws(|w| w.image(&blob).unwrap().0), png);

    // Inviting the same person twice is refused, so nobody shows up twice.
    _a2.send(ClientMsg::Invite {
        name: "ana  ruiz".into(),
        email: String::new(),
        role: String::new(),
        access: None,
    });
    until("duplicate refused", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Error(m) if m.contains("already invited")))
    })
    .await;

    // Ana adds to her name: she stays one person, under the new name.
    _b_client.send(ClientMsg::Rename {
        name: "Ana  Ruiz Vega".into(),
    });
    until("the producer sees her new name", || {
        a.events().iter().any(|e| {
            matches!(e, ClientEvent::Members(m) if m.iter().any(|m| m.name == "Ana Ruiz Vega") && !m.iter().any(|m| m.name == "Ana Ruiz"))
        })
    })
    .await;

    // Removing Ana ends her connection at once; her copy stays.
    let ana = a
        .events()
        .iter()
        .rev()
        .find_map(|e| match e {
            ClientEvent::Members(m) => m.iter().find(|m| m.name == "Ana Ruiz Vega").map(|m| m.id),
            _ => None,
        })
        .unwrap();
    _a2.send(ClientMsg::RemoveMember { member: ana });
    until("Ana is told she was removed", || {
        b.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Rejected(m) if m.contains("removed")))
    })
    .await;
    assert_eq!(b.ws(|w| w.elements().len()), 2, "her copy stays");
}

async fn http_post(addr: std::net::SocketAddr, path: &str, body: &str) -> String {
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    s.write_all(
        format!(
            "POST {path} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .as_bytes(),
    )
    .await
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    out
}

fn json_body(response: &str) -> serde_json::Value {
    let body = response.split("\r\n\r\n").nth(1).unwrap_or("");
    serde_json::from_str(body).unwrap_or(serde_json::Value::Null)
}

/// Someone on the same Wi-Fi asks to join; the producer lets them in with
/// a job, and they pick up an ordinary invite link.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn asking_to_join_on_the_same_network() {
    let dir = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let url = format!("http://{addr}");
    let server = Server::open(ServerConfig {
        data_dir: dir.path().join("server"),
        public_url: url.clone(),
        name: "Laptop".into(),
        setup_code: Some("letmein".into()),
        alert_quiet: ServerConfig::ALERT_QUIET,
        knocks: true,
    })
    .unwrap();
    tokio::spawn(server.clone().serve(listener, std::future::pending()));
    let ws = Workspace::create(dir.path().join("a"), "The Long Night").unwrap();
    let manifest = ws.project().manifest().clone();
    let (token, _) = client::create_on_server(&url, "letmein", "Jo", "", &manifest)
        .await
        .unwrap();
    let a = TestHost::new(ws);
    let rt = tokio::runtime::Handle::current();
    let a_client = client::connect(
        &rt,
        Connection {
            url: url.clone(),
            token,
            device: prepro_core::Uuid::new_v4(),
        },
        a.clone(),
    );
    until("producer connects", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Connected { .. }))
    })
    .await;

    // A wrong production is refused; the right one waits for the producer.
    let wrong = http_post(
        addr,
        "/knock",
        &format!(
            r#"{{"project":"{}","name":"Sam"}}"#,
            prepro_core::Uuid::new_v4()
        ),
    )
    .await;
    assert!(wrong.starts_with("HTTP/1.1 404"), "{wrong}");
    let r = http_post(
        addr,
        "/knock",
        &format!(r#"{{"project":"{}","name":"Sam Lee"}}"#, manifest.id),
    )
    .await;
    let id = json_body(&r)["id"].as_str().unwrap().to_owned();
    assert_eq!(
        json_body(&http_get(addr, &format!("/knock/{id}")).await)["state"],
        "waiting"
    );
    until("producer sees the knock", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Knocks(k) if k.len() == 1 && k[0].name == "Sam Lee"))
    })
    .await;

    a_client.send(ClientMsg::Answer {
        knock: id.parse().unwrap(),
        role: Some("Sound mixer".into()),
        person: None,
    });
    until("producer sees the new member", || {
        a.events().iter().any(|e| matches!(e, ClientEvent::Members(m) if m.iter().any(|m| m.name == "Sam Lee" && m.role == "Sound mixer")))
    })
    .await;
    let answer = json_body(&http_get(addr, &format!("/knock/{id}")).await);
    assert_eq!(answer["state"], "in");
    let link = answer["link"].as_str().unwrap();
    let (base, sam_token) = parse_link(link).unwrap();
    assert_eq!(base, url);
    let (_, name, _, _) = client::peek(&url, &sam_token).await.unwrap();
    assert_eq!(name, "Sam Lee");
    // The answer is picked up once.
    assert!(
        http_get(addr, &format!("/knock/{id}"))
            .await
            .starts_with("HTTP/1.1 404")
    );

    // Turned away.
    let r = http_post(
        addr,
        "/knock",
        &format!(r#"{{"project":"{}","name":"Stranger"}}"#, manifest.id),
    )
    .await;
    let id = json_body(&r)["id"].as_str().unwrap().to_owned();
    until("producer sees the second knock", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Knocks(k) if k.iter().any(|k| k.name == "Stranger")))
    })
    .await;
    a_client.send(ClientMsg::Answer {
        knock: id.parse().unwrap(),
        role: None,
        person: None,
    });
    let mut state = String::new();
    for _ in 0..40 {
        state = json_body(&http_get(addr, &format!("/knock/{id}")).await)["state"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        if state != "waiting" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(state, "out");

    // People on the crew list who haven't joined show as names to claim;
    // someone who typed "Bo" is let in as Bo Diaz from the chart.
    a.ws(|w| {
        w.add_crew(&prepro_core::people::CrewPatch {
            name: Some("Bo Diaz".into()),
            role: Some("Gaffer".into()),
            ..Default::default()
        })
    })
    .unwrap();
    let mut names = serde_json::Value::Null;
    for _ in 0..40 {
        names = json_body(&http_get(addr, &format!("/knock/names/{}", manifest.id)).await);
        if names["names"]
            .as_array()
            .is_some_and(|n| n.iter().any(|n| n == "Bo Diaz"))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        names["names"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n == "Bo Diaz"),
        "{names}"
    );
    assert!(
        !names["names"].as_array().unwrap().iter().any(|n| n == "Jo"),
        "Jo already joined"
    );
    let r = http_post(
        addr,
        "/knock",
        &format!(r#"{{"project":"{}","name":"Bo"}}"#, manifest.id),
    )
    .await;
    let id = json_body(&r)["id"].as_str().unwrap().to_owned();
    until("producer sees Bo", || {
        a.events()
            .iter()
            .any(|e| matches!(e, ClientEvent::Knocks(k) if k.iter().any(|k| k.name == "Bo")))
    })
    .await;
    a_client.send(ClientMsg::Answer {
        knock: id.parse().unwrap(),
        role: Some("Gaffer".into()),
        person: Some("Bo Diaz".into()),
    });
    until("Bo is on the list under the chart's name", || {
        a.events().iter().any(|e| matches!(e, ClientEvent::Members(m) if m.iter().any(|m| m.name == "Bo Diaz") && !m.iter().any(|m| m.name == "Bo")))
    })
    .await;
}
