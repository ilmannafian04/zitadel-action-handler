mod actions;
pub mod config;
mod zitadel;

use std::time::Duration;

use axum::{Json, Router, http::StatusCode, routing::get};
use serde_json::{Value, json};
use tower_http::{
    limit::RequestBodyLimitLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use config::Config;

pub fn app(config: Config) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .nest("/actions", actions::routes(config))
        .layer((
            TraceLayer::new_for_http(),
            SetRequestIdLayer::x_request_id(MakeRequestUuid),
            PropagateRequestIdLayer::x_request_id(),
            TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(10)),
            RequestBodyLimitLayer::new(1024 * 1024),
        ))
}

async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
