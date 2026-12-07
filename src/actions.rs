use std::sync::Arc;

use axum::{
    Router,
    extract::{Path, State},
    http::StatusCode,
    routing::post,
};

use crate::config::{Config, EndpointConfig};

pub(super) fn routes() -> Router<Arc<Config>> {
    Router::new().route("/{name}", post(dispatch_action))
}

async fn dispatch_action(
    Path(name): Path<String>,
    State(config): State<Arc<Config>>,
) -> StatusCode {
    match config.endpoints.get(&name) {
        Some(EndpointConfig::Transform { .. }) => StatusCode::NOT_IMPLEMENTED,
        None => StatusCode::NOT_FOUND,
    }
}
