//! Shared state, events and the build entry point used by both the HTTP
//! handlers and the file watcher.

use crate::compiler::{BuildResult, Compiler};
use crate::error::ApiError;
use crate::{options, project};
use axum::response::sse::Event;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

#[derive(Clone)]
pub enum Ev {
    Building(String),
    Build(BuildResult),
    Changed(String),
}

impl Ev {
    pub fn to_sse(&self) -> Event {
        let (name, data) = match self {
            Ev::Building(p) => ("building", json!({ "path": p })),
            Ev::Changed(p) => ("changed", json!({ "path": p })),
            Ev::Build(r) => ("build", serde_json::to_value(r).unwrap_or(Value::Null)),
        };
        Event::default().event(name).json_data(data).unwrap_or_default()
    }
}

/// What the watcher rebuilds: the last file built from the UI, with its options.
#[derive(Default)]
pub struct Session {
    pub current: Option<String>,
    pub opts: Map<String, Value>,
}

pub struct AppState {
    pub root: PathBuf,
    pub initial: Option<String>,
    pub token: String,
    pub allowed_hosts: Vec<String>,
    pub out_root: PathBuf,
    pub compiler: Compiler,
    pub events: broadcast::Sender<Ev>,
    /// One build or fix at a time.
    pub build_lock: tokio::sync::Mutex<()>,
    pub session: Mutex<Session>,
}

impl AppState {
    pub fn emit(&self, ev: Ev) {
        let _ = self.events.send(ev);
    }
}

pub async fn run_build(
    st: &Arc<AppState>,
    rel: &str,
    opts: &Map<String, Value>,
) -> Result<BuildResult, ApiError> {
    let resolved = options::resolve(opts).map_err(ApiError::bad)?;
    let full = project::resolve(&st.root, rel)?;
    if !full.is_file() {
        return Err(ApiError::not_found("no such file"));
    }
    let _guard = st.build_lock.lock().await;
    {
        let mut s = st.session.lock().unwrap_or_else(|e| e.into_inner());
        s.current = Some(rel.to_string());
        s.opts = opts.clone();
    }
    st.emit(Ev::Building(rel.to_string()));
    let key = project::key(rel);
    let out_dir = st.out_root.join(&key);
    let result = st.compiler.build(&st.root, rel, &out_dir, &key, &resolved).await;
    st.emit(Ev::Build(result.clone()));
    Ok(result)
}
