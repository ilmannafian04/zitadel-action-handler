use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    body::{Body, Bytes},
    extract::{FromRequest, Path, Request, State},
    http::StatusCode,
    middleware::Next,
    response::Response,
};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::config::Config;

pub async fn verify_action_callback(
    Path(name): Path<String>,
    State(config): State<Arc<Config>>,
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let endpoint = config.endpoints.get(&name).ok_or(StatusCode::NOT_FOUND)?;

    if let Some(key) = &endpoint.signing_key {
        let (parts, body) = request.into_parts();
        let signature = parts
            .headers
            .get("ZITADEL-Signature")
            .and_then(|header| header.to_str().ok())
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let body = Bytes::from_request(Request::from_parts(parts.clone(), body), &())
            .await
            .map_err(|rejection| rejection.status())?;
        if !verify_signature(signature, &body, key) {
            return Err(StatusCode::UNAUTHORIZED);
        }
        request = Request::from_parts(parts, Body::from(body));
    }

    request
        .extensions_mut()
        .insert(Arc::clone(&endpoint.action));
    Ok(next.run(request).await)
}

fn verify_signature(header: &str, body: &[u8], key: &str) -> bool {
    let fields = header.split(',').map(str::trim);
    let mut timestamps = fields.clone().filter_map(|field| field.strip_prefix("t="));
    let Some(timestamp) = timestamps
        .next()
        .and_then(|value| value.parse::<u64>().ok())
    else {
        return false;
    };
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
    };
    if timestamps.next().is_some() || timestamp.abs_diff(now.as_secs()) > 5 * 60 {
        return false;
    }

    let mut mac =
        Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts any key length");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(body);

    fields
        .filter_map(|field| field.strip_prefix("v1="))
        .any(|signature| {
            let mut decoded = [0; 32];
            hex::decode_to_slice(signature, &mut decoded).is_ok()
                && mac.clone().verify_slice(&decoded).is_ok()
        })
}
