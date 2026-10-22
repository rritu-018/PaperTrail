use std::time::Instant;

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;
use uuid::Uuid;

use crate::error::ApiError;
use crate::metrics;
use crate::state::AppState;

pub async fn request_context(mut request: Request, next: Next) -> Response {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.len() <= 80 && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    request
        .extensions_mut()
        .insert(RequestId(request_id.clone()));

    let start = Instant::now();
    metrics::HTTP_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    metrics::HTTP_IN_FLIGHT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut response = next.run(request).await;
    metrics::HTTP_IN_FLIGHT.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    metrics::observe_http_latency(elapsed);
    if response.status().is_server_error() || response.status() == StatusCode::TOO_MANY_REQUESTS {
        metrics::HTTP_ERRORS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    tracing::info!(
        method = %method,
        path = %path,
        status = response.status().as_u16(),
        latency_ms = elapsed.round(),
        request_id = %request_id,
        "request"
    );
    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert("x-request-id", value);
    }
    response
}

pub async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    response
}

/// Same-site cookie requests plus an origin check on unsafe methods. Requests
/// without an Origin header (CLI/API clients using bearer sessions) are allowed;
/// browsers always send Origin for cross-origin state-changing requests.
pub async fn csrf_guard(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method();
    let unsafe_method = matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    if unsafe_method {
        if let Some(origin) = request
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
        {
            if !state.config.origin_allowed(origin) {
                return ApiError::Forbidden("Request origin is not allowed.".into())
                    .into_response();
            }
        } else if request
            .headers()
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
            == Some("cross-site")
        {
            return ApiError::Forbidden("Cross-site request blocked.".into()).into_response();
        }
        let content_type = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let is_multipart = content_type.starts_with("multipart/form-data");
        let is_json = content_type.starts_with("application/json");
        if !is_multipart && !is_json && !content_type.is_empty() {
            return ApiError::UnsupportedMedia(
                "Use application/json (or multipart/form-data for uploads).".into(),
            )
            .into_response();
        }
    }
    next.run(request).await
}

#[derive(Clone, Debug)]
pub struct RequestId(pub String);
