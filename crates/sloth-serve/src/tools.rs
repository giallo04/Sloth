// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Runs every `sloth` subcommand for the web UI. The browser sends typed
//! fields, never argv: each value is validated here before it becomes a flag.

use crate::error::ApiError;
use crate::state::AppState;
use crate::{options, project};
use axum::Json;
use axum::extract::{Path as AxPath, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static JOB: AtomicU64 = AtomicU64::new(1);

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Req {
    command: String,
    path: String,
    set: String,
    limit: String,
    dfam: String,
    only: String,
    export: Vec<String>,
    stats: bool,
    fix: bool,
    check: bool,
    view: Vec<String>,
    cutaway: String,
    zoom: String,
    size: String,
    turntable: String,
    smooth: String,
    no_legend: bool,
    printer: String,
    topic: String,
    bundle: String,
    format: String,
    what: String,
}

/// A free-text value: one line, and never something the CLI could read as a flag.
fn value(v: &str) -> Result<String, String> {
    let v = v.trim();
    if v.starts_with('-') || v.chars().any(char::is_control) || v.len() > 200 {
        return Err(format!("invalid value `{v}`"));
    }
    Ok(v.to_string())
}

fn opt(a: &mut Vec<String>, flag: &str, v: &str) -> Result<(), String> {
    let v = value(v)?;
    if !v.is_empty() {
        a.extend([flag.to_string(), v]);
    }
    Ok(())
}

/// `a=1; b=2` becomes a repeated flag. `;` keeps commas usable inside values.
fn pairs(a: &mut Vec<String>, flag: &str, text: &str) -> Result<(), String> {
    for p in text
        .split([';', '\n'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        if !p.contains('=') {
            return Err(format!("`{p}` must look like name=value"));
        }
        opt(a, flag, p)?;
    }
    Ok(())
}

/// Arguments for one command. `file` is already checked to be inside the project.
fn args(r: &Req, out: &str) -> Result<Vec<String>, String> {
    let mut a = vec![r.command.clone()];
    let file = r.path.clone();
    match r.command.as_str() {
        "build" => {
            a.extend([file, "--out".into(), out.into()]);
            const F: [&str; 6] = ["stl", "3mf", "obj", "ply", "glb", "png"];
            if r.export.iter().any(|f| !F.contains(&f.as_str())) {
                return Err("unknown export format".into());
            }
            opt(&mut a, "--export", &r.export.join(","))?;
            opt(&mut a, "--only", &r.only)?;
            pairs(&mut a, "--set", &r.set)?;
            pairs(&mut a, "--limit", &r.limit)?;
            pairs(&mut a, "--dfam", &r.dfam)?;
            if r.stats {
                a.push("--stats".into());
            }
        }
        "check" => {
            a.push(file);
            if r.fix {
                a.push("--fix".into());
            }
        }
        "estimate" => {
            a.push(file);
            pairs(&mut a, "--set", &r.set)?;
            pairs(&mut a, "--limit", &r.limit)?;
        }
        "preview" => {
            a.extend([file, "--out".into(), out.into()]);
            opt(&mut a, "--part", &r.only)?;
            opt(&mut a, "--view", &r.view.join(","))?;
            opt(&mut a, "--cutaway", &r.cutaway)?;
            opt(&mut a, "--zoom", &r.zoom)?;
            opt(&mut a, "--size", &r.size)?;
            opt(&mut a, "--turntable", &r.turntable)?;
            opt(&mut a, "--smooth", &r.smooth)?;
            pairs(&mut a, "--set", &r.set)?;
            if r.no_legend {
                a.push("--no-legend".into());
            }
        }
        "fmt" => {
            a.push(file);
            if r.check {
                a.push("--check".into());
            }
        }
        "calibrate" => {
            a.extend(["--out".into(), file]);
            opt(&mut a, "--printer", &r.printer)?;
        }
        "docs" => {
            opt(&mut a, "--topic", &r.topic)?;
            opt(&mut a, "--bundle", &r.bundle)?;
            opt(&mut a, "--format", &r.format)?;
        }
        "builtins" => a.push("--json".into()),
        "schema" => opt(&mut a, "", &r.what).map(|()| a.retain(|s| !s.is_empty()))?,
        "version" => {}
        other => return Err(format!("unknown command `{other}`")),
    }
    Ok(a)
}

fn files(dir: &Path, base: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.path().is_dir() {
            files(&e.path(), base, out);
        } else if let Some(r) = project::rel(base, &e.path()) {
            out.push(r);
        }
    }
}

pub async fn run(
    State(st): State<Arc<AppState>>,
    Json(mut req): Json<Req>,
) -> Result<Json<Value>, ApiError> {
    let needs_file = ["build", "check", "estimate", "preview", "fmt", "calibrate"]
        .contains(&req.command.as_str());
    if needs_file {
        let full = project::resolve(&st.root, &req.path)?;
        if req.command == "calibrate" {
            if full.exists() {
                return Err(ApiError::bad("that file already exists: choose a new name"));
            }
        } else if !full.is_file() {
            return Err(ApiError::not_found("no such file"));
        }
        // A leading `./` stops a file name such as `-x.sloth` being read as a flag.
        req.path = format!("./{}", req.path);
    }

    let job = JOB.fetch_add(1, Ordering::SeqCst);
    let dir: PathBuf = st.out_root.join("jobs").join(job.to_string());
    let mut argv = args(&req, &dir.to_string_lossy()).map_err(ApiError::bad)?;

    // Build and check honour what was chosen in the Options dialog.
    if matches!(req.command.as_str(), "build" | "check") {
        let opts = st
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .opts
            .clone();
        let chosen = options::resolve(&opts).map_err(ApiError::bad)?;
        argv.extend(chosen.common);
        if req.command == "build" {
            argv.extend(chosen.args);
        }
    }

    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let _guard = st.build_lock.lock().await;
    let o = st
        .compiler
        .run(&st.root, &argv, Duration::from_secs(300))
        .await
        .map_err(ApiError::internal)?;

    let mut made = Vec::new();
    files(&dir, &dir, &mut made);
    made.sort();
    Ok(Json(json!({
        "code": o.status.code(),
        "command": format!("sloth {}", argv.join(" ")),
        "stdout": String::from_utf8_lossy(&o.stdout),
        "stderr": String::from_utf8_lossy(&o.stderr),
        "job": job,
        "files": made,
    })))
}

pub async fn download(
    State(st): State<Arc<AppState>>,
    AxPath((job, name)): AxPath<(u64, String)>,
) -> Result<Response, ApiError> {
    if !Path::new(&name)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(ApiError::bad("invalid file path"));
    }
    let bytes = tokio::fs::read(st.out_root.join("jobs").join(job.to_string()).join(&name))
        .await
        .map_err(|_| ApiError::not_found("no such file"))?;
    let mime = mime_guess::from_path(&name).first_or_octet_stream();
    Ok((
        [(header::CONTENT_TYPE, mime.essence_str().to_string())],
        bytes,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(v: Value) -> Req {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn builds_flags_and_rejects_injection() {
        let r = req(
            json!({"command":"build","path":"./a.sloth","export":["stl","3mf"],"set":"n=2; v=[1,2]"}),
        );
        assert_eq!(
            args(&r, "o").unwrap(),
            [
                "build",
                "./a.sloth",
                "--out",
                "o",
                "--export",
                "stl,3mf",
                "--set",
                "n=2",
                "--set",
                "v=[1,2]"
            ]
        );
        assert!(args(&req(json!({"command":"build","only":"--out"})), "o").is_err());
        assert!(args(&req(json!({"command":"serve"})), "o").is_err());
    }
}
