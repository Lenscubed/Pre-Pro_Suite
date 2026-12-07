//! Runs a sync server with a small sample production, for trying the phone
//! view: `cargo run -p prepro-sync --example demo_server`.

use prepro_core::{CallTimesPatch, CastCallPatch, CastPatch, CrewPatch, LocationPatch, Workspace};
use prepro_sync::{Server, ServerConfig, client};

#[tokio::main]
async fn main() {
    let dir = std::env::temp_dir().join(format!("prepro-demo-{}", std::process::id()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:7979")
        .await
        .unwrap();
    let url = "http://127.0.0.1:7979".to_string();
    let server = Server::open(ServerConfig {
        data_dir: dir.join("server"),
        public_url: url.clone(),
        name: "Demo".into(),
        setup_code: Some("demo".into()),
        alert_quiet: ServerConfig::ALERT_QUIET,
        knocks: false,
    })
    .unwrap();
    tokio::spawn(server.clone().serve(listener, std::future::pending()));

    let mut ws = Workspace::create(dir.join("app"), "The Long Night").unwrap();
    ws.import_script(
        "INT. KITCHEN - NIGHT\n\nMara loads an old REVOLVER.\n\nMARA\nNot tonight.\n\nEXT. STREET - DAY\n\nHALE waits by the car.\n",
        "Draft",
    )
    .unwrap();
    let day = ws
        .add_shoot_day(&chrono::Local::now().format("%Y-%m-%d").to_string())
        .unwrap()
        .days[0]
        .id;
    for s in ws.board().unscheduled {
        ws.move_strip(&s.sid, Some(day), 99).unwrap();
    }
    let mara = ws.add_element("cast", "MARA", "").unwrap();
    ws.update_cast(
        mara.id,
        &CastPatch {
            actor: Some("Sam Lee".into()),
            ..Default::default()
        },
    )
    .unwrap();
    ws.update_cast_call(
        day,
        Some(mara.id),
        "MARA",
        &CastCallPatch {
            on_set: Some("8:00 AM".into()),
            makeup: Some("7:15 AM".into()),
            pickup: Some("6:45 AM".into()),
        },
    )
    .unwrap();
    let crew = ws
        .add_crew(&CrewPatch {
            name: Some("Ana Ruiz".into()),
            role: Some("Gaffer".into()),
            department: Some("Electric".into()),
            ..Default::default()
        })
        .unwrap();
    ws.update_crew_call(day, crew[0].id, "6:30 AM").unwrap();
    ws.update_call_times(
        day,
        &CallTimesPatch {
            crew_call: Some("7:00 AM".into()),
            shoot_call: Some("8:30 AM".into()),
            lunch: Some("1:00 PM".into()),
            weather: Some("Rain, 48°F".into()),
            sunset: Some("4:52 PM".into()),
            notes: Some("Closed set for scene 1. Bring rain gear.".into()),
            ..Default::default()
        },
    )
    .unwrap();
    ws.update_location(
        "KITCHEN",
        &LocationPatch {
            address: Some("12 Elm St".into()),
            hospital: Some("St. Mary's, 3 mi".into()),
            parking: Some("Street parking on Oak".into()),
            ..Default::default()
        },
    )
    .unwrap();

    let manifest = ws.project().manifest().clone();
    let (token, _) = client::create_on_server(&url, "demo", "Jo", "", &manifest)
        .await
        .unwrap();
    struct H(std::sync::Mutex<Workspace>);
    impl client::Host for H {
        fn with_ws<R>(&self, f: impl FnOnce(&mut Workspace) -> R) -> Option<R> {
            self.0.lock().ok().map(|mut w| f(&mut w))
        }
        fn event(&self, _: prepro_sync::ClientEvent) {}
    }
    let h = std::sync::Arc::new(H(std::sync::Mutex::new(ws)));
    let c = client::connect(
        &tokio::runtime::Handle::current(),
        prepro_sync::Connection {
            url: url.clone(),
            token: token.clone(),
            device: prepro_core::Uuid::new_v4(),
        },
        h,
    );
    c.send(prepro_sync::ClientMsg::Invite {
        name: "Ana Ruiz".into(),
        email: String::new(),
        role: "2nd assistant director".into(),
        access: None,
    });
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    println!("producer link: {url}/join/{token}");
    std::future::pending::<()>().await;
}
