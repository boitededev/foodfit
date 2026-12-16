mod ciqual;
mod config;
mod db;
mod food;
mod google_health;
mod server;
mod session;

use std::net::SocketAddr;

use tokio::net::TcpListener;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::server::{build_router, AppState};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("fitfood=info,warn")),
        )
        .init();

    let cfg = Config::from_env();
    let addr: SocketAddr = cfg.addr.parse().unwrap_or_else(|e| {
        error!("adresse ADDR invalide ({}): {e}", cfg.addr);
        std::process::exit(1);
    });

    if !cfg.google_configured() {
        info!("Google Health non configuré : mode mono-utilisateur local activé");
    } else if cfg.allowed_emails.trim().is_empty() {
        info!("Google Health configuré (ouvert aux testeurs OAuth)");
    } else {
        info!("Google Health configuré avec liste ALLOWED_EMAILS");
    }

    let state = AppState::new(cfg).unwrap_or_else(|e| {
        error!("impossible d'initialiser la base SQLite : {e}");
        std::process::exit(1);
    });

    let app = build_router(state);
    let listener = TcpListener::bind(addr).await.unwrap_or_else(|e| {
        error!("écoute sur {addr} impossible : {e}");
        std::process::exit(1);
    });

    info!("FitFood v2 (Rust) prêt sur http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap_or_else(|e| error!("erreur serveur : {e}"));
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("arrêt propre de FitFood v2");
}
