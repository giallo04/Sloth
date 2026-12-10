//! Request filter for every route.
//!
//! - `Host` must be the loopback name and port we bound (DNS rebinding).
//! - State-changing requests with an `Origin` must come from our own page.
//! - Everything under `/api/` needs the session token printed at start-up,
//!   in `?token=` or in the `x-sloth-token` header.
//! - Responses carry a strict CSP and `no-referrer`.

use crate::state::AppState;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

const CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net; \
style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' data: blob:; \
worker-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

pub async fn guard(State(st): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    let host = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    if !st.allowed_hosts.iter().any(|a| a == host) {
        return (StatusCode::FORBIDDEN, "unexpected Host header").into_response();
    }
    if !matches!(*req.method(), Method::GET | Method::HEAD) {
        if let Some(o) = req.headers().get(header::ORIGIN).and_then(|o| o.to_str().ok()) {
            if o != format!("http://{host}") {
                return (StatusCode::FORBIDDEN, "cross-origin request").into_response();
            }
        }
    }
    if req.uri().path().starts_with("/api/") {
        let ok = token_of(&req).is_some_and(|t| ct_eq(t.as_bytes(), st.token.as_bytes()));
        if !ok {
            return (StatusCode::UNAUTHORIZED, "missing or wrong token").into_response();
        }
    }
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(CSP));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    resp
}

fn token_of(req: &Request) -> Option<String> {
    if let Some(h) = req.headers().get("x-sloth-token").and_then(|v| v.to_str().ok()) {
        return Some(h.to_string());
    }
    req.uri()
        .query()?
        .split('&')
        .find_map(|kv| kv.strip_prefix("token="))
        .map(str::to_string)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
