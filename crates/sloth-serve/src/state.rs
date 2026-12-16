// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Shared state, build preemption, and anti-echo file tracking.

use crate::compiler::{BuildResult, Compiler};
use crate::error::ApiError;
use crate::{options, project};
use axum::response::sse::Event;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, broadcast};

#[derive(Clone)]
pub enum Ev {
    Building(String),
    Build(BuildResult),
    Changed(String),
    TreeChanged,
}

impl Ev {
    pub fn to_sse(&self) -> Event {
        let (name, data) = match self {
            Ev::Building(p) => ("building", json!({ "path": p })),
            Ev::Changed(p) => ("changed", json!({ "path": p })),
            Ev::TreeChanged => ("tree_changed", json!({})),
            Ev::Build(r) => ("build", serde_json::to_value(r).unwrap_or(Value::Null)),
        };
        Event::default()
            .event(name)
            .json_data(data)
            .unwrap_or_default()
    }
}

#[derive(Default)]
pub struct Session {
    pub current: Option<String>,
    pub opts: Map<String, Value>,
    /// Hash dei contenuti appena scritti dall'API per ignorare l'eco del watcher
    pub self_writes: HashMap<String, [u8; 32]>,
}

pub struct AppState {
    pub root: PathBuf,
    pub initial: Option<String>,
    pub token: String,
    pub allowed_hosts: Vec<String>,
    pub out_root: PathBuf,
    pub compiler: Compiler,
    pub events: broadcast::Sender<Ev>,
    pub build_lock: tokio::sync::Mutex<()>,
    pub build_gen: AtomicU64,
    pub cancel_notify: Notify,
    pub session: Mutex<Session>,
}

impl AppState {
    pub fn emit(&self, ev: Ev) {
        let _ = self.events.send(ev);
    }

    pub fn record_self_write(&self, rel: &str, content: &[u8]) {
        let hash = *blake3::hash(content).as_bytes();
        let mut s = self.session.lock().unwrap_or_else(|e| e.into_inner());
        s.self_writes.insert(rel.to_string(), hash);
    }

    pub fn is_self_write(&self, rel: &str, content: &[u8]) -> bool {
        let hash = *blake3::hash(content).as_bytes();
        let mut s = self.session.lock().unwrap_or_else(|e| e.into_inner());
        if s.self_writes.get(rel) == Some(&hash) {
            s.self_writes.remove(rel);
            true
        } else {
            false
        }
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

    // Incrementa generazione e segnala eventuale build attiva di terminare subito
    let my_gen = st.build_gen.fetch_add(1, Ordering::SeqCst) + 1;
    st.cancel_notify.notify_waiters();

    let _guard = st.build_lock.lock().await;

    // Se nel frattempo è arrivata una build ancora più recente, salta questa
    if st.build_gen.load(Ordering::SeqCst) != my_gen {
        return Ok(BuildResult {
            path: rel.to_string(),
            diagnostics: vec![],
            parts: vec![],
            elapsed_ms: 0,
            cancelled: true,
        });
    }

    {
        let mut s = st.session.lock().unwrap_or_else(|e| e.into_inner());
        s.current = Some(rel.to_string());
        s.opts = opts.clone();
    }

    st.emit(Ev::Building(rel.to_string()));
    let key = project::key(rel);
    let out_dir = st.out_root.join(&key);

    // Esegue il compilatore ma lo interrompe (kill_on_drop) se arriva una nuova richiesta
    let build_fut = st.compiler.build(&st.root, rel, &out_dir, &key, &resolved);
    let result = tokio::select! {
        res = build_fut => res,
        _ = async {
            loop {
                st.cancel_notify.notified().await;
                if st.build_gen.load(Ordering::SeqCst) != my_gen {
                    break;
                }
            }
        } => {
            BuildResult {
                path: rel.to_string(),
                diagnostics: vec![],
                parts: vec![],
                elapsed_ms: 0,
                cancelled: true,
            }
        }
    };

    if !result.cancelled {
        st.emit(Ev::Build(result.clone()));
    }
    Ok(result)
}
