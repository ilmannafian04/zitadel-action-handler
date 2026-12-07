use std::sync::Arc;

use axum::{
    Router,
    body::Bytes,
    extract::{FromRequest, Path, Request, State},
    http::{StatusCode, header::CONTENT_TYPE},
    response::IntoResponse,
    routing::post,
};
use jaq_core::{Ctx, Vars, data::JustLut};
use jaq_json::Val;
use serde_json::Value;

use crate::config::{CompiledFilter, Config, EndpointConfig};

pub(super) fn routes() -> Router<Arc<Config>> {
    Router::new().route("/{name}", post(dispatch_action))
}

async fn dispatch_action(
    Path(name): Path<String>,
    State(config): State<Arc<Config>>,
    request: Request,
) -> Result<impl IntoResponse, StatusCode> {
    let Some(endpoint) = config.endpoints.get(&name) else {
        return Err(StatusCode::NOT_FOUND);
    };

    match endpoint {
        EndpointConfig::Transform { jq } => {
            let body = Bytes::from_request(request, &())
                .await
                .map_err(|rejection| rejection.status())?;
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
