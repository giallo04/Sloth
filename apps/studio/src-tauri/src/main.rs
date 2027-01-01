// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::{Value, json};
use sloth_engine::pool::WorkerPool;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tauri::State;
use tauri::ipc::Response;

struct EngineState {
    pool: Arc<WorkerPool>,
    out_dir: PathBuf,
}

impl EngineState {
    fn new() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
        let pool = WorkerPool::new(exe, vec!["--engine-worker".into()]);
        pool.warm_standby_async();
        Ok(Self {
            pool,
            out_dir: std::env::temp_dir().join("sloth-studio-preview"),
        })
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

#[tauri::command(async)]
fn language_metadata(state: State<'_, EngineState>) -> Result<Value, String> {
    state.pool.call_check("language_metadata", json!({}))
}

#[tauri::command(async)]
fn check_buffer(state: State<'_, EngineState>, params: Value) -> Result<Value, String> {
    state.pool.call_check("check", params)
}

#[tauri::command(async)]
fn format_buffer(state: State<'_, EngineState>, params: Value) -> Result<Value, String> {
    state.pool.call_check("format", params)
}

#[tauri::command(async)]
fn migrate_buffer(state: State<'_, EngineState>, params: Value) -> Result<Value, String> {
    state.pool.call_check("migrate", params)
}

#[tauri::command(async)]
fn estimate_buffer(state: State<'_, EngineState>, params: Value) -> Result<Value, String> {
    state
        .pool
        .call_build("estimate", params, Duration::from_secs(60))
}

#[tauri::command(async)]
fn tokens_buffer(state: State<'_, EngineState>, params: Value) -> Result<Value, String> {
    state.pool.call_check("tokens", params)
}

#[tauri::command(async)]
fn generate_calibrate(
    state: State<'_, EngineState>,
    printer: Option<String>,
) -> Result<Value, String> {
    state
        .pool
        .call_check("calibrate", json!({ "printer": printer }))
}

#[tauri::command(async)]
fn build_buffer(
    state: State<'_, EngineState>,
    mut params: Value,
    timeout_s: Option<u64>,
) -> Result<Value, String> {
    if params.get("out_dir").is_none()
        && let Some(obj) = params.as_object_mut()
    {
        obj.insert(
            "out_dir".into(),
            Value::String(state.out_dir.to_string_lossy().into_owned()),
        );
    }
    let timeout = Duration::from_secs(timeout_s.unwrap_or(120).clamp(5, 900));
    state.pool.call_build("build", params, timeout)
}

#[tauri::command]
fn cancel_build(state: State<'_, EngineState>) {
    state.pool.cancel_build();
}

#[tauri::command(async)]
fn build_example(state: State<'_, EngineState>, rel_path: String) -> Result<Value, String> {
    let file = find_repo_file(&rel_path)?;
    state.pool.call_build(
        "build",
        json!({
            "path": file.to_string_lossy(),
            "rev": 1,
            "out_dir": state.out_dir.to_string_lossy(),
        }),
        Duration::from_secs(120),
    )
}

/// `.sloth` file passed on the command line (file association on Windows and Linux).
#[tauri::command]
fn startup_file() -> Option<String> {
    std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| p.extension().is_some_and(|x| x == "sloth") && p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("cannot read `{path}`: {e}"))
}

#[tauri::command]
fn write_text_file_atomic(path: String, content: String) -> Result<(), String> {
    let dest = Path::new(&path);
    let parent = dest.parent().ok_or("invalid destination path")?;
    let file_name = dest
        .file_name()
        .ok_or("missing file name")?
        .to_string_lossy();
    let tmp = parent.join(format!(".{file_name}.sloth.tmp"));
    std::fs::write(&tmp, content.as_bytes())
        .map_err(|e| format!("cannot write temporary file `{}`: {e}", tmp.display()))?;
    std::fs::rename(&tmp, dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("cannot save `{}`: {e}", dest.display())
    })
}

#[derive(serde::Serialize)]
struct SlothFile {
    name: String,
    path: String,
}

#[tauri::command(async)]
fn list_sloth_files(dir: String) -> Result<Vec<SlothFile>, String> {
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("cannot open `{dir}`: {e}"))?;
    let mut files: Vec<SlothFile> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "sloth"))
        .filter_map(|p| {
            Some(SlothFile {
                name: p.file_name()?.to_string_lossy().into_owned(),
                path: p.to_string_lossy().into_owned(),
            })
        })
        .collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

#[tauri::command(async)]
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

    let state = EngineState::new().expect("failed to initialize engine pool");
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            language_metadata,
            check_buffer,
            build_buffer,
            cancel_build,
            format_buffer,
            migrate_buffer,
            estimate_buffer,
            tokens_buffer,
            generate_calibrate,
            build_example,
            read_text_file,
            startup_file,
            list_sloth_files,
            write_text_file_atomic,
            read_glb
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sloth Studio");
}
