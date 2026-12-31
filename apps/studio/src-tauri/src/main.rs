// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::State;
use tauri::ipc::Response;

struct WorkerProcess {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl WorkerProcess {
    fn spawn() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
        let mut child = Command::new(exe)
            .arg("--engine-worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot spawn engine worker: {e}"))?;
        let stdin = child.stdin.take().ok_or("worker stdin unavailable")?;
        let stdout = BufReader::new(child.stdout.take().ok_or("worker stdout unavailable")?);
        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }

    fn call(&mut self, id: u64, method: &str, params: Value) -> Result<Value, String> {
        let line = serde_json::to_string(&json!({
            "id": id,
            "method": method,
            "params": params,
        }))
        .map_err(|e| e.to_string())?;
        writeln!(self.stdin, "{line}").map_err(|e| format!("worker write failed: {e}"))?;
        self.stdin
            .flush()
            .map_err(|e| format!("worker flush failed: {e}"))?;

        let mut resp_line = String::new();
        let n = self
            .stdout
            .read_line(&mut resp_line)
            .map_err(|e| format!("worker read failed: {e}"))?;
        if n == 0 {
            return Err("engine worker exited unexpectedly".into());
        }
        let resp: Value =
            serde_json::from_str(&resp_line).map_err(|e| format!("invalid worker JSON: {e}"))?;
        if let Some(err) = resp.get("error").filter(|v| !v.is_null()) {
            return Err(err["message"].as_str().unwrap_or("worker error").to_string());
        }
        Ok(resp["result"].clone())
    }
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct EngineState {
    worker: Mutex<Option<WorkerProcess>>,
    next_id: AtomicU64,
    out_dir: PathBuf,
}

impl EngineState {
    fn new() -> Self {
        Self {
            worker: Mutex::new(None),
            next_id: AtomicU64::new(1),
            out_dir: std::env::temp_dir().join("sloth-studio-preview"),
        }
    }

    fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut guard = self.worker.lock().map_err(|_| "worker mutex poisoned")?;
        if guard.is_none() {
            *guard = Some(WorkerProcess::spawn()?);
        }
        let worker = guard.as_mut().ok_or("worker missing")?;
        match worker.call(id, method, params) {
            Ok(v) => Ok(v),
            Err(e) => {
                // Drop dead worker so the next call restarts cleanly.
                *guard = None;
                Err(e)
            }
        }
    }
}

fn find_repo_file(rel_path: &str) -> Result<PathBuf, String> {
    let rel = Path::new(rel_path);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("invalid relative path".into());
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    for dir in cwd.ancestors() {
        let candidate = dir.join(rel);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!("cannot find `{rel_path}` from `{}`", cwd.display()))
}

#[tauri::command]
fn build_example(state: State<'_, EngineState>, rel_path: String) -> Result<Value, String> {
    let file = find_repo_file(&rel_path)?;
    state.call(
        "build",
        json!({
            "path": file.to_string_lossy(),
            "out_dir": state.out_dir.to_string_lossy(),
        }),
    )
}

#[tauri::command]
fn read_glb(state: State<'_, EngineState>, glb_path: String) -> Result<Response, String> {
    let p = Path::new(&glb_path)
        .canonicalize()
        .map_err(|e| format!("invalid GLB path: {e}"))?;
    let root = state
        .out_dir
        .canonicalize()
        .map_err(|e| format!("output dir missing: {e}"))?;
    if !p.starts_with(&root) {
        return Err("GLB path outside preview directory".into());
    }
    let bytes = std::fs::read(&p).map_err(|e| format!("cannot read GLB: {e}"))?;
    Ok(Response::new(bytes))
}

fn main() {
    if std::env::args().any(|a| a == "--engine-worker") {
        if let Err(e) = sloth_engine::run_stdio() {
            eprintln!("sloth-engine-worker: {e}");
            std::process::exit(1);
        }
        return;
    }

    tauri::Builder::default()
        .manage(EngineState::new())
        .invoke_handler(tauri::generate_handler![build_example, read_glb])
        .run(tauri::generate_context!())
        .expect("error while running Sloth Studio");
}
