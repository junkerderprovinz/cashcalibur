use std::path::PathBuf;

use anyhow::Context;
use cointriumph::app::App;
use cointriumph::{clockwork, log};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let port = std::env::var("PORT").ok().map_or(Ok(4480), |p| p.parse::<u16>()).context("PORT is not a port number")?;
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        reqwest::get(format!("http://127.0.0.1:{port}/health")).await?.error_for_status()?;
        return Ok(());
    }
    log::start();
    let dir = PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| "data".into()));
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let app = App::open(&dir, || jiff::ZonedDateTime::now().date())?.answering_to(&std::env::var("ALLOWED_HOSTS").unwrap_or_default());
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await.with_context(|| format!("listen on port {port}"))?;
    tracing::info!("CoinTriumph {} listens on port {port}", env!("CARGO_PKG_VERSION"));
    tokio::spawn(clockwork::run(app.clone()));
    // Open pages keep a connection for news, which would hold up the exit.
    tokio::select! {
        done = axum::serve(listener, app.router()).into_future() => done?,
        () = stopped() => {}
    }
    Ok(())
}

async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
