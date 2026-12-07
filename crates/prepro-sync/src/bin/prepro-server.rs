//! `prepro-server`: the self-hosted Pre-Pro Suite sync server.
//!
//! Settings come from environment variables, so it runs the same way as a
//! plain program or in Docker:
//!
//! - `PREPRO_DATA`        where projects are kept (default `./prepro-data`)
//! - `PREPRO_PORT`        port to listen on (default 7878)
//! - `PREPRO_PUBLIC_URL`  the address people use, for invite links
//!   (default `http://<this computer's LAN address>:<port>`)
//! - `PREPRO_NAME`        what the app calls this server (default "Sync server")
//! - `PREPRO_SETUP_CODE`  code needed to put a new project here (default: made
//!   on first start and saved in `<data>/setup-code`)

use std::path::PathBuf;

use prepro_sync::net::lan_ip;
use prepro_sync::{Server, ServerConfig};

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port: u16 = env("PREPRO_PORT")
        .and_then(|p| p.parse().ok())
        .unwrap_or(7878);
    let data_dir = PathBuf::from(env("PREPRO_DATA").unwrap_or_else(|| "prepro-data".into()));
    let public_url = env("PREPRO_PUBLIC_URL").unwrap_or_else(|| {
        let ip = lan_ip().map_or("localhost".to_string(), |i| i.to_string());
        format!("http://{ip}:{port}")
    });
    let server = Server::open(ServerConfig {
        data_dir: data_dir.clone(),
        public_url: public_url.clone(),
        name: env("PREPRO_NAME").unwrap_or_else(|| "Sync server".into()),
        setup_code: env("PREPRO_SETUP_CODE"),
        alert_quiet: ServerConfig::ALERT_QUIET,
        knocks: false,
    })?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    println!("Pre-Pro Suite sync server");
    println!("  address:    {public_url}");
    println!("  data:       {}", data_dir.display());
    println!("  setup code: {}", server.setup_code());
    println!("  projects:   {}", server.projects().len());
    println!(
        "In the app, open your production, choose Work together > Use your production's own server, and enter the address and setup code."
    );
    server
        .serve(listener, async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}
