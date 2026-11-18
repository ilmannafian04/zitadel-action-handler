use std::time::Duration;

use axum::{Json, Router, http::StatusCode, routing::get};
use serde_json::{Value, json};
use tower_http::{
    limit::RequestBodyLimitLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

pub const MAX_REQUEST_BODY_BYTES: usize = 1024 * 1024;

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

pub fn app() -> Router {
    Router::new().route("/healthz", get(healthz)).layer((
        TraceLayer::new_for_http(),
        SetRequestIdLayer::x_request_id(MakeRequestUuid),
        PropagateRequestIdLayer::x_request_id(),
        TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, REQUEST_TIMEOUT),
        RequestBodyLimitLayer::new(MAX_REQUEST_BODY_BYTES),
    ))
}

async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
