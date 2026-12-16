// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Runs the `sloth` binary as a subprocess, like `sloth-mcp` does, so the
//! server never links the compiler and a crash or a huge model cannot take it
//! down. This is the only file that knows the CLI flags and output shapes:
//! if `docs/cli.md` says otherwise, fix it here.

use crate::options::Resolved;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};
use tokio::process::Command;

#[derive(Clone, Serialize)]
pub struct Part {
    pub name: String,
    pub glb: String,
    pub hash: String,
    pub triangles: Option<u64>,
    pub volume_mm3: Option<f64>,
    pub size_mm: Option<[f64; 3]>,
}

#[derive(Clone, Serialize)]
pub struct BuildResult {
    pub path: String,
    pub diagnostics: Vec<Value>,
    pub parts: Vec<Part>,
    pub elapsed_ms: u64,
    pub cancelled: bool,
}

pub struct Compiler {
    exe: PathBuf,
}

impl Compiler {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe }
    }

    pub async fn run(
        &self,
        cwd: &Path,
        args: &[String],
        timeout: Duration,
    ) -> Result<Output, String> {
        let child = Command::new(&self.exe)
            .args(args)
            .current_dir(cwd)
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("cannot start {}: {e}", self.exe.display()))?;

        // On timeout or cancellation the future is dropped, which drops and kills the child.
        match tokio::time::timeout(timeout, child.wait_with_output()).await {
            Ok(Ok(o)) => Ok(o),
            Ok(Err(e)) => Err(e.to_string()),
            Err(_) => Err(format!(
                "build stopped after {} s (time limit)",
                timeout.as_secs()
            )),
        }
    }

    /// Runs `sloth build` directly (which already executes frontend check + evaluation + meshing).
    /// Never fails: problems become diagnostics.
    pub async fn build(
        &self,
        root: &Path,
        rel: &str,
        out_dir: &Path,
        key: &str,
        opts: &Resolved,
    ) -> BuildResult {
        let t0 = Instant::now();
        let done = |diagnostics: Vec<Value>, parts: Vec<Part>, cancelled: bool| BuildResult {
            path: rel.to_string(),
            diagnostics,
            parts,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            cancelled,
        };

        let staging_dir = out_dir.with_extension("staging");
        let _ = tokio::fs::remove_dir_all(&staging_dir).await;
        if let Err(e) = tokio::fs::create_dir_all(&staging_dir).await {
            return done(
                vec![internal(&format!("cannot create staging folder: {e}"))],
                vec![],
                false,
            );
        }

        // `sloth build <file> --out <dir> --export glb --format json` (docs/cli.md)
        let mut args: Vec<String> = vec![
            "build".into(),
            rel.to_string(),
            "--out".into(),
            staging_dir.to_string_lossy().into_owned(),
            "--export".into(),
            "glb".into(),
            "--format".into(),
            "json".into(),
        ];
        args.extend(opts.common.iter().cloned());
        args.extend(opts.args.iter().cloned());

        let out = match self.run(root, &args, opts.timeout).await {
            Ok(o) => o,
            Err(e) => {
                let _ = tokio::fs::remove_dir_all(&staging_dir).await;
                return done(vec![internal(&e)], vec![], false);
            }
        };

        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let mut diags = collect_diags(&stdout);
        diags.extend(collect_diags(&stderr));
        let mut diags = dedupe(diags);

        let parts = find_parts(&staging_dir, key).await;

        if !out.status.success() && !has_error(&diags) && parts.is_empty() {
            let tail: String = stderr
                .trim()
                .chars()
                .rev()
                .take(600)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            diags.push(internal(&format!(
                "sloth build failed ({}). {tail}",
                out.status
            )));
        }

        // Atomic directory swap so readers never see partial GLB files.
        if !parts.is_empty() || !has_error(&diags) {
            let _ = tokio::fs::remove_dir_all(out_dir).await;
            if let Err(e) = tokio::fs::rename(&staging_dir, out_dir).await {
                diags.push(internal(&format!("cannot finalize output folder: {e}")));
            }
        } else {
            let _ = tokio::fs::remove_dir_all(&staging_dir).await;
        }

        done(diags, parts, false)
    }

    /// `sloth check --fix`: applies every fix the compiler marks `machine`.
    pub async fn fix(&self, root: &Path, rel: &str) -> Result<(), String> {
        let args = vec!["check".to_string(), rel.to_string(), "--fix".into()];
        self.run(root, &args, Duration::from_secs(60))
            .await
            .map(|_| ())
    }
}

fn internal(msg: &str) -> Value {
    json!({
        "code": "SERVE-E0001",
        "severity": "error",
        "message": msg,
        "help": null,
        "span": { "line": 1, "col": 1, "end_col": null },
        "fix": null
    })
}

fn has_error(d: &[Value]) -> bool {
    d.iter().any(|x| x["severity"] == "error")
}

fn dedupe(d: Vec<Value>) -> Vec<Value> {
    let mut seen = HashSet::new();
    d.into_iter()
        .filter(|x| {
            seen.insert(format!(
                "{}|{}|{}|{}",
                x["code"], x["message"], x["span"]["line"], x["span"]["col"]
            ))
        })
        .collect()
}

/// Every `*.glb` in the output folder is a part; stats come from `report.json` when present.
async fn find_parts(out_dir: &Path, key: &str) -> Vec<Part> {
    let report: Value = tokio::fs::read_to_string(out_dir.join("report.json"))
        .await
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);

    let mut names = Vec::new();
    if let Ok(mut rd) = tokio::fs::read_dir(out_dir).await {
        while let Ok(Some(e)) = rd.next_entry().await {
            if let Ok(name) = e.file_name().into_string() {
                if name.ends_with(".glb") {
                    names.push(name);
                }
            }
        }
    }
    names.sort();

    let mut parts = Vec::with_capacity(names.len());
    for file in names {
        if let Ok(bytes) = tokio::fs::read(out_dir.join(&file)).await {
            let name = file.trim_end_matches(".glb").to_string();
            let (triangles, volume_mm3, size_mm) = stats(&report, &name);
            parts.push(Part {
                glb: format!("/api/models/{key}/{}", pct(&file)),
                hash: blake3::hash(&bytes).to_hex().as_str()[..16].to_string(),
                name,
                triangles,
                volume_mm3,
                size_mm,
            });
        }
    }
    parts
}

fn stats(report: &Value, name: &str) -> (Option<u64>, Option<f64>, Option<[f64; 3]>) {
    let list = ["parts", "objects", "items"]
        .iter()
        .find_map(|k| report.get(k).and_then(Value::as_array));
    let Some(item) = list.and_then(|l| {
        l.iter()
            .find(|p| p.get("name").and_then(Value::as_str) == Some(name))
    }) else {
        return (None, None, None);
    };
    let triangles = ["triangles", "triangle_count", "tris"]
        .iter()
        .find_map(|k| item.get(k)?.as_u64());
    let volume = ["volume_mm3", "volume"]
        .iter()
        .find_map(|k| item.get(k)?.as_f64());
    let size = ["size_mm", "size", "bbox_size"].iter().find_map(|k| {
        let a = item.get(k)?.as_array()?;
        Some([
            a.first()?.as_f64()?,
            a.get(1)?.as_f64()?,
            a.get(2)?.as_f64()?,
        ])
    });
    (triangles, volume, size)
}

/// Percent-encodes a file name for use in a URL path.
fn pct(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Reads diagnostics from the output of `sloth check/build --format json`.
/// Accepts an array, an object with a `diagnostics` array, or JSON lines.
pub fn collect_diags(text: &str) -> Vec<Value> {
    let t = text.trim();
    if t.is_empty() {
        return vec![];
    }
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        return from_value(&v);
    }
    t.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .flat_map(|v| from_value(&v))
        .collect()
}

fn from_value(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.iter().filter_map(normalize).collect(),
        Value::Object(o) => match o.get("diagnostics") {
            Some(Value::Array(a)) => a.iter().filter_map(normalize).collect(),
            _ => normalize(v).into_iter().collect(),
        },
        _ => vec![],
    }
}

/// Maps one compiler diagnostic to the shape the frontend reads:
/// `{code, severity, message, help, span:{line,col,end_col}, fix}`.
fn normalize(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let code = o
        .get("code")
        .or_else(|| o.get("id"))
        .and_then(Value::as_str)?;
    let sev = o
        .get("severity")
        .or_else(|| o.get("level"))
        .and_then(Value::as_str)
        .map(str::to_lowercase)
        .unwrap_or_else(|| {
            if code.contains("-E") {
                "error".into()
            } else {
                "warning".into()
            }
        });
    let severity = if sev.starts_with("err") {
        "error"
    } else if sev.starts_with("warn") {
        "warning"
    } else {
        "info"
    };
    let text = |ks: &[&str]| {
        ks.iter()
            .find_map(|k| o.get(*k)?.as_str())
            .map(String::from)
    };
    let (line, col, end_col) = span(o);
    Some(json!({
        "code": code,
        "severity": severity,
        "message": text(&["message", "msg"]).unwrap_or_default(),
        "help": text(&["help"]),
        "span": { "line": line, "col": col, "end_col": end_col },
        "fix": o.get("fix").filter(|f| !f.is_null()),
    }))
}

fn span(o: &Map<String, Value>) -> (u64, u64, Option<u64>) {
    let top = Value::Object(o.clone());
    let get = |v: &Value, ks: &[&str]| ks.iter().find_map(|k| v.get(*k)?.as_u64());
    let sp = o.get("span").filter(|s| s.is_object()).unwrap_or(&top);
    let start = sp.get("start").filter(|s| s.is_object()).unwrap_or(sp);
    let line = get(start, &["line"])
        .or_else(|| get(&top, &["line"]))
        .unwrap_or(1);
    let col = get(start, &["col", "column"])
        .or_else(|| get(&top, &["col", "column"]))
        .unwrap_or(1);
    let end_col = match sp.get("end").filter(|e| e.is_object()) {
        Some(e) if get(e, &["line"]).unwrap_or(line) == line => get(e, &["col", "column"]),
        Some(_) => None,
        None => get(sp, &["end_col", "end_column"]),
    };
    (line, col, end_col)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_flat_and_nested_spans() {
        let a = collect_diags(
            r#"[{"code":"FRM-E4012","severity":"error","message":"m","span":{"line":3,"col":16,"end_col":18},"fix":{"description":"insert mm"}}]"#,
        );
        assert_eq!(a[0]["span"]["line"], 3);
        assert_eq!(a[0]["span"]["end_col"], 18);
        assert_eq!(a[0]["fix"]["description"], "insert mm");
        let b = collect_diags(
            r#"{"diagnostics":[{"code":"FRM-P0002","level":"Warning","message":"x","span":{"start":{"line":1,"column":2},"end":{"line":1,"column":9}}}]}"#,
        );
        assert_eq!(
            (
                b[0]["severity"].as_str(),
                b[0]["span"]["col"].as_u64(),
                b[0]["span"]["end_col"].as_u64()
            ),
            (Some("warning"), Some(2), Some(9))
        );
    }

    #[test]
    fn reads_json_lines_and_ignores_noise() {
        let d =
            collect_diags("compiling...\n{\"code\":\"FRM-W9900\",\"message\":\"open\"}\nnot json");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0]["severity"], "warning");
    }

    #[test]
    fn encodes_names() {
        assert_eq!(pct("Mia parte.glb"), "Mia%20parte.glb");
    }
}
