// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Request filter: Host check, Origin check, Token/Cookie auth, strict CSP.

use crate::state::AppState;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use std::sync::Arc;

const COOKIE_NAME: &str = "sloth_session";
const CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval' blob: https://cdn.jsdelivr.net; \
style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' data: blob:; \
worker-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

pub async fn guard(State(st): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    if !st.allowed_hosts.iter().any(|a| a == host) {
        return (StatusCode::FORBIDDEN, "unexpected Host header").into_response();
    }

    if !matches!(*req.method(), Method::GET | Method::HEAD) {
        if let Some(o) = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|o| o.to_str().ok())
        {
            if o != format!("http://{host}") {
                return (StatusCode::FORBIDDEN, "cross-origin request").into_response();
            }
        }
    }

    // Se l'URL contiene ?token= valido, imposta il cookie HttpOnly e pulisci l'URL con un redirect
    if req.uri().path() == "/" {
        if let Some(q_tok) = query_token(&req) {
            if ct_eq(q_tok.as_bytes(), st.token.as_bytes()) {
                let mut resp = Redirect::to("/").into_response();
                let cookie = format!("{COOKIE_NAME}={}; Path=/; HttpOnly; SameSite=Lax", st.token);
                if let Ok(val) = HeaderValue::from_str(&cookie) {
                    resp.headers_mut().insert(header::SET_COOKIE, val);
                }
                return apply_security_headers(resp);
            }
        }
    }

    if req.uri().path().starts_with("/api/") {
        let ok = extract_token(&req).is_some_and(|t| ct_eq(t.as_bytes(), st.token.as_bytes()));
        if !ok {
            return (StatusCode::UNAUTHORIZED, "missing or invalid session token").into_response();
        }
    }

    apply_security_headers(next.run(req).await)
}

fn apply_security_headers(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    resp
}

fn query_token(req: &Request) -> Option<String> {
    req.uri()
        .query()?
        .split('&')
        .find_map(|kv| kv.strip_prefix("token="))
        .map(str::to_string)
}

fn extract_token(req: &Request) -> Option<String> {
    if let Some(h) = req
        .headers()
        .get("x-sloth-token")
        .and_then(|v| v.to_str().ok())
    {
        return Some(h.to_string());
    }
    if let Some(q) = query_token(req) {
        return Some(q);
    }
    let cookies = req.headers().get(header::COOKIE)?.to_str().ok()?;
    cookies.split(';').find_map(|c| {
        let (k, v) = c.trim().split_once('=')?;
        (k == COOKIE_NAME).then(|| v.to_string())
    })
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
