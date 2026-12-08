use std::sync::Arc;

use axum::{
    Extension, Router,
    body::Bytes,
    extract::{Path, rejection::BytesRejection},
    http::{StatusCode, header::CONTENT_TYPE},
    middleware,
    response::IntoResponse,
    routing::post,
};
use jaq_core::{Ctx, Vars, data::JustLut};
use jaq_json::Val;
use serde_json::Value;

use crate::{
    config::{ActionConfig, CompiledFilter, Config},
    zitadel::verify_action_callback,
};

pub fn routes(config: Config) -> Router {
    Router::new().route(
        "/{name}",
        post(dispatch_action).route_layer(middleware::from_fn_with_state(
            Arc::new(config),
            verify_action_callback,
        )),
    )
}

async fn dispatch_action(
    Path(name): Path<String>,
    Extension(action): Extension<Arc<ActionConfig>>,
    body: Result<Bytes, BytesRejection>,
) -> Result<impl IntoResponse, StatusCode> {
    match action.as_ref() {
        ActionConfig::Transform { jq } => {
            let body = body.map_err(|rejection| rejection.status())?;
            let input = jaq_json::read::parse_single(&body).map_err(|_| StatusCode::BAD_REQUEST)?;

            let output = execute_transform(jq, input).map_err(|reason| {
                tracing::warn!(action = %name, reason, "jq transform failed");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;
            Ok(([(CONTENT_TYPE, "application/json")], output))
        }
    }
}

fn execute_transform(jq: &CompiledFilter, input: Val) -> Result<Vec<u8>, &'static str> {
    let ctx = Ctx::<JustLut<Val>>::new(&jq.lut, Vars::new([]));
    let mut outputs = jq.id.run((ctx, input));
    let output = match outputs.next() {
        Some(Ok(value)) => value,
        Some(Err(_)) => return Err("filter evaluation failed"),
        None => return Err("filter emitted no values"),
    };
    match outputs.next() {
        Some(Ok(_)) => return Err("filter emitted multiple values"),
        Some(Err(_)) => return Err("filter evaluation failed"),
        None => {}
    }

    let mut json = Vec::new();
    jaq_json::write::write(&mut json, &Default::default(), 0, &output)
        .map_err(|_| "failed to write filter output")?;
    serde_json::from_slice::<Value>(&json).map_err(|_| "filter output is not valid JSON")?;
    Ok(json)
}
