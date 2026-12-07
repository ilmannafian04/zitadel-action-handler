use std::{env, io::ErrorKind, path::Path};

use tokio::net::TcpListener;
use zitadel_action_handler::config::{AppConfig, Config};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app_config = AppConfig::from_env()?;
    tracing_subscriber::fmt()
        .with_env_filter(app_config.log_filter)
        .init();

    let config_path = env::var_os("CONFIG_PATH");
    let path = config_path
        .as_deref()
        .map(Path::new)
        .unwrap_or_else(|| Path::new("config.yaml"));
    let config = match Config::load(path) {
        Err(err) if config_path.is_none() && err.kind() == ErrorKind::NotFound => Config::default(),
        result => result?,
    };
    tracing::info!(
        endpoints = config.endpoints.len(),
        "configuration initialized"
    );

    let listener = TcpListener::bind((app_config.host.as_str(), app_config.port)).await?;
    let addr = listener.local_addr()?;
    tracing::info!(%addr, "listening");

    axum::serve(listener, zitadel_action_handler::app(config))
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }

    tracing::info!("shutdown signal received");
}
