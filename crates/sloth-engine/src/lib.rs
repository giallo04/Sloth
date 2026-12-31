// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Ciclo JSON-RPC su stdio per il worker del motore Sloth Studio (M0).
//!
//! Mantiene caldo `manifold.wasm` in un processo separato dalla UI.

use serde::{Deserialize, Serialize};
use sloth_core::{BuildOptions, build_source};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Deserialize)]
pub struct WorkerRequest {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct WorkerResponse {
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<WorkerError>,
}

#[derive(Debug, Serialize)]
pub struct WorkerError {
    pub code: i32,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct BuildParams {
    pub path: String,
    #[serde(default)]
    pub out_dir: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BuiltPartInfo {
    pub name: String,
    pub glb_path: String,
    pub triangles: usize,
    pub size_mm: [f64; 3],
    pub volume_mm3: f64,
}

#[derive(Debug, Serialize)]
pub struct BuildResponse {
    pub parts: Vec<BuiltPartInfo>,
    pub elapsed_ms: f64,
    pub front_ms: f64,
    pub globals_ms: f64,
    pub parts_ms: f64,
    pub wasm_compile_count: u64,
    pub wasm_warm: bool,
    pub errors: u32,
    pub warnings: u32,
}

/// Esegue una richiesta JSON-RPC e restituisce `(response, should_quit)`.
pub fn handle_request(req: WorkerRequest) -> (WorkerResponse, bool) {
    match req.method.as_str() {
        "ping" => (
            WorkerResponse {
                id: req.id,
                result: Some(serde_json::json!({
                    "ok": true,
                    "wasm_warm": sloth_kernel_manifold::is_warm(),
                    "wasm_compile_count": sloth_kernel_manifold::compile_count(),
                })),
                error: None,
            },
            false,
        ),
        "warmup" => {
            let t0 = Instant::now();
            match sloth_kernel_manifold::probe() {
                Ok(()) => (
                    WorkerResponse {
                        id: req.id,
                        result: Some(serde_json::json!({
                            "elapsed_ms": t0.elapsed().as_secs_f64() * 1000.0,
                            "wasm_warm": sloth_kernel_manifold::is_warm(),
                            "wasm_compile_count": sloth_kernel_manifold::compile_count(),
                        })),
                        error: None,
                    },
                    false,
                ),
                Err(msg) => (
                    WorkerResponse {
                        id: req.id,
                        result: None,
                        error: Some(WorkerError {
                            code: -32001,
                            message: msg,
                        }),
                    },
                    false,
                ),
            }
        }
        "build" => {
            let params: BuildParams = match serde_json::from_value(req.params) {
                Ok(p) => p,
                Err(e) => {
                    return (
                        WorkerResponse {
                            id: req.id,
                            result: None,
                            error: Some(WorkerError {
                                code: -32602,
                                message: format!("invalid build params: {e}"),
                            }),
                        },
                        false,
                    );
                }
            };
            let source = match params.source {
                Some(s) => s,
                None => match std::fs::read_to_string(&params.path) {
                    Ok(s) => s,
                    Err(e) => {
                        return (
                            WorkerResponse {
                                id: req.id,
                                result: None,
                                error: Some(WorkerError {
                                    code: -32002,
                                    message: format!("cannot read `{}`: {e}", params.path),
                                }),
                            },
                            false,
                        );
                    }
                },
            };
            let out_dir = params
                .out_dir
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::temp_dir().join("sloth-studio-worker"));
            if let Err(e) = std::fs::create_dir_all(&out_dir) {
                return (
                    WorkerResponse {
                        id: req.id,
                        result: None,
                        error: Some(WorkerError {
                            code: -32003,
                            message: format!(
                                "cannot create output dir `{}`: {e}",
                                out_dir.display()
                            ),
                        }),
                    },
                    false,
                );
            }

            let t0 = Instant::now();
            let opts = BuildOptions {
                export_glb: true,
                ..Default::default()
            };
            let built = build_source(&params.path, &source, &opts);
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

            let mut parts = Vec::new();
            for file in &built.extra_files {
                if !file.file_name.ends_with(".glb") {
                    continue;
                }
                let out_path = write_atomic(&out_dir, &file.file_name, &file.bytes);
                let out_path = match out_path {
                    Ok(p) => p,
                    Err(e) => {
                        return (
                            WorkerResponse {
                                id: req.id,
                                result: None,
                                error: Some(WorkerError {
                                    code: -32004,
                                    message: e,
                                }),
                            },
                            false,
                        );
                    }
                };
                let name = file.file_name.trim_end_matches(".glb").to_string();
                let rep = built.project_report.parts.iter().find(|p| p.name == name);
                parts.push(BuiltPartInfo {
                    name,
                    glb_path: out_path.to_string_lossy().into_owned(),
                    triangles: rep.map_or(0, |r| r.triangles),
                    size_mm: rep.map_or([0.0; 3], |r| r.bbox.size),
                    volume_mm3: rep.map_or(0.0, |r| r.volume_mm3),
                });
            }

            let resp = BuildResponse {
                parts,
                elapsed_ms,
                front_ms: built.stats.front_ms,
                globals_ms: built.stats.globals_ms,
                parts_ms: built.stats.parts_ms,
                wasm_compile_count: sloth_kernel_manifold::compile_count(),
                wasm_warm: sloth_kernel_manifold::is_warm(),
                errors: built.diagnostic_report.summary.errors,
                warnings: built.diagnostic_report.summary.warnings,
            };
            (
                WorkerResponse {
                    id: req.id,
                    result: serde_json::to_value(resp).ok(),
                    error: None,
                },
                false,
            )
        }
        "shutdown" => (
            WorkerResponse {
                id: req.id,
                result: Some(serde_json::json!({ "ok": true })),
                error: None,
            },
            true,
        ),
        other => (
            WorkerResponse {
                id: req.id,
                result: None,
                error: Some(WorkerError {
                    code: -32601,
                    message: format!("unknown method `{other}`"),
                }),
            },
            false,
        ),
    }
}

fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let dest = dir.join(name);
    let tmp = dir.join(format!(".{name}.tmp"));
    std::fs::write(&tmp, bytes).map_err(|e| format!("cannot write `{}`: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &dest).map_err(|e| {
        format!(
            "cannot rename `{}` -> `{}`: {e}",
            tmp.display(),
            dest.display()
        )
    })?;
    Ok(dest)
}

/// Esegue il ciclo JSON-RPC su stdin/stdout fino a `shutdown` o EOF.
pub fn run_stdio() -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<WorkerRequest>(trimmed) {
            Ok(req) => {
                let (resp, quit) = handle_request(req);
                let json = serde_json::to_string(&resp)?;
                writeln!(out, "{json}")?;
                out.flush()?;
                if quit {
                    break;
                }
                continue;
            }
            Err(e) => WorkerResponse {
                id: 0,
                result: None,
                error: Some(WorkerError {
                    code: -32700,
                    message: format!("parse error: {e}"),
                }),
            },
        };
        let json = serde_json::to_string(&resp)?;
        writeln!(out, "{json}")?;
        out.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_build_reuses_compiled_wasm() {
        let (r1, q1) = handle_request(WorkerRequest {
            id: 1,
            method: "build".into(),
            params: serde_json::json!({
                "path": "inline.sloth",
                "source": "sloth 1.2;\npart Cube() { box(size: [10mm, 10mm, 10mm]) }\n",
                "out_dir": std::env::temp_dir().join("sloth-engine-test-1").to_string_lossy(),
            }),
        });
        assert!(!q1);
        assert!(r1.error.is_none(), "unexpected error: {:?}", r1.error);
        let v1 = r1.result.unwrap();
        let c1 = v1["wasm_compile_count"].as_u64().unwrap();
        assert_eq!(c1, 1, "expected manifold.wasm compiled exactly once");
        assert_eq!(v1["wasm_warm"].as_bool(), Some(true));
        assert!(!v1["parts"].as_array().unwrap().is_empty());

        let (r2, q2) = handle_request(WorkerRequest {
            id: 2,
            method: "build".into(),
            params: serde_json::json!({
                "path": "inline.sloth",
                "source": "sloth 1.2;\npart Cube2() { box(size: [20mm, 10mm, 10mm]) }\n",
                "out_dir": std::env::temp_dir().join("sloth-engine-test-2").to_string_lossy(),
            }),
        });
        assert!(!q2);
        assert!(r2.error.is_none(), "unexpected error: {:?}", r2.error);
        let v2 = r2.result.unwrap();
        let c2 = v2["wasm_compile_count"].as_u64().unwrap();
        assert_eq!(c2, c1, "second build must not recompile manifold.wasm");
    }
}
