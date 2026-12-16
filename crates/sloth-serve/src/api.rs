// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! HTTP routes. Paths are relative to the project folder; the browser never
//! sees or sends an absolute path.

use crate::compiler::BuildResult;
use crate::error::ApiError;
use crate::state::{AppState, run_build};
use crate::{assets, guard, options, project, tools};
use axum::extract::{DefaultBodyLimit, Path as AxPath, Query, State};
use axum::http::header;
use axum::response::sse::{KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::convert::Infallible;
use std::sync::Arc;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

pub fn router(st: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(assets::index))
        .route("/assets/{*path}", get(assets::asset))
        .route("/api/project", get(project_info))
        .route("/api/file", get(read_file).put(write_file))
        .route("/api/schema", get(schema))
        .route("/api/build", post(build))
        .route("/api/fix", post(fix))
        .route("/api/events", get(events))
        .route("/api/run", post(tools::run))
        .route("/api/files/{job}/{*name}", get(tools::download))
        .route("/api/models/{key}/{name}", get(model))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(st.clone(), guard::guard))
        .with_state(st)
}

type St = State<Arc<AppState>>;

#[derive(Deserialize)]
struct PathQuery {
    path: String,
}

#[derive(Deserialize)]
struct WriteReq {
    path: String,
    content: String,
}

#[derive(Deserialize)]
struct BuildReq {
    path: String,
    #[serde(default)]
    options: Map<String, Value>,
}

#[derive(Deserialize)]
struct FixReq {
    path: String,
}

async fn project_info(State(st): St) -> Json<Value> {
    let name = st
        .root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Json(json!({
        "name": name,
        "files": project::list_files(&st.root),
        "initial": st.initial
    }))
}

async fn read_file(State(st): St, Query(q): Query<PathQuery>) -> Result<Json<Value>, ApiError> {
    let full = project::resolve(&st.root, &q.path)?;
    let content = tokio::fs::read_to_string(&full)
        .await
        .map_err(|_| ApiError::not_found("cannot read file"))?;
    Ok(Json(json!({ "path": q.path, "content": content })))
}

async fn write_file(State(st): St, Json(req): Json<WriteReq>) -> Result<Json<Value>, ApiError> {
    let full = project::resolve(&st.root, &req.path)?;
    st.record_self_write(&req.path, req.content.as_bytes());
    tokio::fs::write(&full, req.content)
        .await
        .map_err(|e| ApiError::internal(format!("cannot save: {e}")))?;
    Ok(Json(json!({ "ok": true })))
}

async fn schema() -> Json<Value> {
    Json(options::schema_json())
}

async fn build(State(st): St, Json(req): Json<BuildReq>) -> Result<Json<BuildResult>, ApiError> {
    run_build(&st, &req.path, &req.options).await.map(Json)
}

/// Applies the compiler's safe fixes to the file and returns the new text.
async fn fix(State(st): St, Json(req): Json<FixReq>) -> Result<Json<Value>, ApiError> {
    let full = project::resolve(&st.root, &req.path)?;
    if !full.is_file() {
        return Err(ApiError::not_found("no such file"));
    }
    let _guard = st.build_lock.lock().await;
    st.compiler
        .fix(&st.root, &req.path)
        .await
        .map_err(ApiError::internal)?;
    let content = tokio::fs::read_to_string(&full)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    st.record_self_write(&req.path, content.as_bytes());
    Ok(Json(json!({ "content": content })))
}

async fn events(
    State(st): St,
) -> Sse<impl Stream<Item = Result<axum::response::sse::Event, Infallible>>> {
    let stream = BroadcastStream::new(st.events.subscribe())
        .filter_map(|m| m.ok().map(|ev| Ok::<_, Infallible>(ev.to_sse())));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// Serves a GLB written by a build. Only `<hex key>/<name>.glb` is reachable.
async fn model(
    State(st): St,
    AxPath((key, name)): AxPath<(String, String)>,
) -> Result<Response, ApiError> {
    let key_ok = !key.is_empty() && key.bytes().all(|b| b.is_ascii_hexdigit());
    let name_ok =
        name.ends_with(".glb") && !name.starts_with('.') && !name.contains(['/', '\\', '\0']);
    if !key_ok || !name_ok {
        return Err(ApiError::bad("invalid model path"));
    }
    let bytes = tokio::fs::read(st.out_root.join(&key).join(&name))
        .await
        .map_err(|_| ApiError::not_found("no such model"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "model/gltf-binary"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        bytes,
    )
        .into_response())
}
