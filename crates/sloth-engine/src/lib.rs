// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Ciclo JSON-RPC su stdio e pool di worker per il motore Sloth Studio (M1).
//!
//! Mantiene caldo `manifold.wasm` in un processo separato dalla UI.

pub mod pool;

use serde_json::json;
use sloth_core::{build_source_with_provider, check_source_with_provider};
use sloth_ops::{
    calibrate_source, count_tokens, format_checked, language_metadata, localize_diagnostics,
    migrate_checked, to_build_options,
};
use sloth_protocol::{
    BuildParams, BuildResponse, BuildStatsDto, BuiltPartInfo, CalibrateParams, CalibrateResponse,
    CheckParams, CheckResponse, ExportedFileInfo, SourceParams, TextTransformResponse,
    TokensParams, TokensResponse, WorkerError, WorkerRequest, WorkerResponse,
    convert_diagnostic_offsets,
};
use sloth_syntax::normalize_source;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn err_resp(id: u64, code: i32, message: impl Into<String>) -> WorkerResponse {
    WorkerResponse {
        id,
        result: None,
        error: Some(WorkerError {
            code,
            message: message.into(),
        }),
    }
}

fn ok_resp(id: u64, value: serde_json::Value) -> WorkerResponse {
    WorkerResponse {
        id,
        result: Some(value),
        error: None,
    }
}

fn normalized_buffers(raw: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    raw.iter()
        .map(|(k, v)| (k.clone(), normalize_source(v)))
        .collect()
}

fn lookup_buffer(buffers: &BTreeMap<String, String>, path: &Path) -> Option<String> {
    let key = path.to_string_lossy();
    if let Some(s) = buffers.get(key.as_ref()) {
        return Some(s.clone());
    }
    let slash = key.replace('\\', "/");
    if let Some(s) = buffers.get(&slash) {
        return Some(s.clone());
    }
    None
}

fn resolve_source(
    path: &str,
    explicit: Option<String>,
    buffers: &BTreeMap<String, String>,
) -> Result<String, String> {
    if let Some(s) = explicit {
        return Ok(s);
    }
    if let Some(s) = buffers.get(path) {
        return Ok(s.clone());
    }
    std::fs::read_to_string(path).map_err(|e| format!("cannot read `{path}`: {e}"))
}

/// Esegue una richiesta JSON-RPC e restituisce `(response, should_quit)`.
pub fn handle_request(req: WorkerRequest) -> (WorkerResponse, bool) {
    match req.method.as_str() {
        "ping" => (
            ok_resp(
                req.id,
                json!({
                    "ok": true,
                    "pid": std::process::id(),
                    "wasm_warm": sloth_kernel_manifold::is_warm(),
                    "wasm_compile_count": sloth_kernel_manifold::compile_count(),
                }),
            ),
            false,
        ),
        "warmup" => {
            let t0 = Instant::now();
            match sloth_kernel_manifold::probe() {
                Ok(()) => (
                    ok_resp(
                        req.id,
                        json!({
                            "elapsed_ms": t0.elapsed().as_secs_f64() * 1000.0,
                            "pid": std::process::id(),
                            "wasm_warm": sloth_kernel_manifold::is_warm(),
                            "wasm_compile_count": sloth_kernel_manifold::compile_count(),
                        }),
                    ),
                    false,
                ),
                Err(msg) => (err_resp(req.id, -32001, msg), false),
            }
        }
        "language_metadata" => (
            ok_resp(
                req.id,
                serde_json::to_value(language_metadata()).unwrap_or(json!({})),
            ),
            false,
        ),
        "check" => (handle_check(req.id, req.params), false),
        "build" => (handle_build(req.id, req.params, false), false),
        "estimate" => (handle_build(req.id, req.params, true), false),
        "format" => (handle_format(req.id, req.params), false),
        "migrate" => (handle_migrate(req.id, req.params), false),
        "tokens" => (handle_tokens(req.id, req.params), false),
        "calibrate" => (handle_calibrate(req.id, req.params), false),
        "shutdown" => (ok_resp(req.id, json!({ "ok": true })), true),
        other => (
            err_resp(req.id, -32601, format!("unknown method `{other}`")),
            false,
        ),
    }
}

fn handle_check(id: u64, raw_params: serde_json::Value) -> WorkerResponse {
    let params: CheckParams = match serde_json::from_value(raw_params) {
        Ok(p) => p,
        Err(e) => return err_resp(id, -32602, format!("invalid check params: {e}")),
    };
    let source = match resolve_source(&params.path, None, &params.buffers) {
        Ok(s) => s,
        Err(e) => return err_resp(id, -32002, e),
    };
    let norm_bufs = normalized_buffers(&params.buffers);
    let norm_main = normalize_source(&source);
    let provider = |p: &Path| lookup_buffer(&norm_bufs, p);
    let project_root = params.project_root.as_deref().map(Path::new);

    let t0 = Instant::now();
    let out = check_source_with_provider(
        &params.path,
        &source,
        params.apply_fixes,
        params.deny_warnings,
        if norm_bufs.is_empty() {
            None
        } else {
            Some(&provider)
        },
        project_root,
    );
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let mut diagnostics = out.report.diagnostics;
    localize_diagnostics(&mut diagnostics, params.lang.as_deref());
    for d in &mut diagnostics {
        convert_diagnostic_offsets(d, &norm_main, &norm_bufs);
    }

    let resp = CheckResponse {
        rev: params.rev,
        diagnostics,
        fixed_source: out.fixed_source,
        errors: out.report.summary.errors,
        warnings: out.report.summary.warnings,
        elapsed_ms,
    };
    ok_resp(id, serde_json::to_value(resp).unwrap_or(json!({})))
}

fn handle_build(id: u64, raw_params: serde_json::Value, force_dry_run: bool) -> WorkerResponse {
    let params: BuildParams = match serde_json::from_value(raw_params) {
        Ok(p) => p,
        Err(e) => return err_resp(id, -32602, format!("invalid build params: {e}")),
    };
    let source = match resolve_source(&params.path, params.source, &params.buffers) {
        Ok(s) => s,
        Err(e) => return err_resp(id, -32002, e),
    };
    let out_dir = params
        .out_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("sloth-studio-worker"));
    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        return err_resp(
            id,
            -32003,
            format!("cannot create output dir `{}`: {e}", out_dir.display()),
        );
    }

    let norm_bufs = normalized_buffers(&params.buffers);
    let norm_main = normalize_source(&source);
    let provider = |p: &Path| lookup_buffer(&norm_bufs, p);
    let project_root = params.project_root.as_deref().map(Path::new);

    let mut opts = to_build_options(&params.options);
    if force_dry_run {
        opts.dry_run = true;
    } else if !opts.dry_run && params.options.exports.is_empty() {
        // Anteprima live: di default produce almeno GLB per la viewport 3D.
        opts.export_glb = true;
    }

    let t0 = Instant::now();
    let built = build_source_with_provider(
        &params.path,
        &source,
        &opts,
        if norm_bufs.is_empty() {
            None
        } else {
            Some(&provider)
        },
        project_root,
    );
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let mut files = Vec::new();
    let mut stl_paths: BTreeMap<String, String> = BTreeMap::new();
    let mut glb_paths: BTreeMap<String, String> = BTreeMap::new();

    for f in &built.stl_files {
        let out_path = match write_atomic(&out_dir, &f.file_name, &f.bytes) {
            Ok(p) => p,
            Err(e) => return err_resp(id, -32004, e),
        };
        let path_str = out_path.to_string_lossy().into_owned();
        let name = f.file_name.trim_end_matches(".stl").to_string();
        stl_paths.insert(name, path_str.clone());
        files.push(ExportedFileInfo {
            file_name: f.file_name.clone(),
            path: path_str,
            bytes: f.bytes.len(),
            hash: blake3::hash(&f.bytes).to_hex().to_string(),
        });
    }

    for f in &built.extra_files {
        let out_path = match write_atomic(&out_dir, &f.file_name, &f.bytes) {
            Ok(p) => p,
            Err(e) => return err_resp(id, -32004, e),
        };
        let path_str = out_path.to_string_lossy().into_owned();
        if let Some(name) = f.file_name.strip_suffix(".glb") {
            glb_paths.insert(name.to_string(), path_str.clone());
        }
        files.push(ExportedFileInfo {
            file_name: f.file_name.clone(),
            path: path_str,
            bytes: f.bytes.len(),
            hash: blake3::hash(&f.bytes).to_hex().to_string(),
        });
    }

    let parts = built
        .project_report
        .parts
        .iter()
        .map(|rep| BuiltPartInfo {
            name: rep.name.clone(),
            glb_path: glb_paths.get(&rep.name).cloned(),
            stl_path: stl_paths.get(&rep.name).cloned(),
            triangles: rep.triangles,
            size_mm: rep.bbox.size,
            volume_mm3: rep.volume_mm3,
            hash: rep.ir_hash.clone(),
        })
        .collect();

    let mut diagnostics = built.diagnostic_report.diagnostics;
    localize_diagnostics(&mut diagnostics, params.options.lang.as_deref());
    for d in &mut diagnostics {
        convert_diagnostic_offsets(d, &norm_main, &norm_bufs);
    }

    let resp = BuildResponse {
        rev: params.rev,
        parts,
        files,
        diagnostics,
        stats: BuildStatsDto {
            front_ms: built.stats.front_ms,
            globals_ms: built.stats.globals_ms,
            parts_ms: built.stats.parts_ms,
            total_ms: built.stats.total_ms,
        },
        elapsed_ms,
        wasm_compile_count: sloth_kernel_manifold::compile_count(),
        wasm_warm: sloth_kernel_manifold::is_warm(),
        errors: built.diagnostic_report.summary.errors,
        warnings: built.diagnostic_report.summary.warnings,
        exit_code: built.exit_code,
    };
    ok_resp(id, serde_json::to_value(resp).unwrap_or(json!({})))
}

fn handle_format(id: u64, raw_params: serde_json::Value) -> WorkerResponse {
    let params: SourceParams = match serde_json::from_value(raw_params) {
        Ok(p) => p,
        Err(e) => return err_resp(id, -32602, format!("invalid format params: {e}")),
    };
    let norm = normalize_source(&params.source);
    let empty = BTreeMap::new();
    let resp = match format_checked(&params.path, &params.source) {
        Ok((text, changed)) => TextTransformResponse {
            text: Some(text),
            changed,
            diagnostics: Vec::new(),
        },
        Err(mut diagnostics) => {
            localize_diagnostics(&mut diagnostics, params.lang.as_deref());
            for d in &mut diagnostics {
                convert_diagnostic_offsets(d, &norm, &empty);
            }
            TextTransformResponse {
                text: None,
                changed: false,
                diagnostics,
            }
        }
    };
    ok_resp(id, serde_json::to_value(resp).unwrap_or(json!({})))
}

fn handle_migrate(id: u64, raw_params: serde_json::Value) -> WorkerResponse {
    let params: SourceParams = match serde_json::from_value(raw_params) {
        Ok(p) => p,
        Err(e) => return err_resp(id, -32602, format!("invalid migrate params: {e}")),
    };
    let norm = normalize_source(&params.source);
    let empty = BTreeMap::new();
    let resp = match migrate_checked(&params.path, &params.source) {
        Ok((text, changed)) => TextTransformResponse {
            text: Some(text),
            changed,
            diagnostics: Vec::new(),
        },
        Err(mut diagnostics) => {
            localize_diagnostics(&mut diagnostics, params.lang.as_deref());
            for d in &mut diagnostics {
                convert_diagnostic_offsets(d, &norm, &empty);
            }
            TextTransformResponse {
                text: None,
                changed: false,
                diagnostics,
            }
        }
    };
    ok_resp(id, serde_json::to_value(resp).unwrap_or(json!({})))
}

fn handle_tokens(id: u64, raw_params: serde_json::Value) -> WorkerResponse {
    let params: TokensParams = match serde_json::from_value(raw_params) {
        Ok(p) => p,
        Err(e) => return err_resp(id, -32602, format!("invalid tokens params: {e}")),
    };
    let total = count_tokens(&params.path, &params.source);
    ok_resp(
        id,
        serde_json::to_value(TokensResponse {
            total,
            path: params.path,
        })
        .unwrap_or(json!({})),
    )
}

fn handle_calibrate(id: u64, raw_params: serde_json::Value) -> WorkerResponse {
    let params: CalibrateParams = match serde_json::from_value(raw_params) {
        Ok(p) => p,
        Err(e) => return err_resp(id, -32602, format!("invalid calibrate params: {e}")),
    };
    let printer = params.printer.unwrap_or_else(|| "bambu-a1".to_string());
    let source = calibrate_source(&printer);
    ok_resp(
        id,
        serde_json::to_value(CalibrateResponse { source, printer }).unwrap_or(json!({})),
    )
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
    // Deep models recurse far beyond the main thread's stack (1 MB on Windows):
    // serve requests on a large one, as the CLI does.
    std::thread::Builder::new()
        .name("sloth-engine".into())
        .stack_size(WORKER_STACK_BYTES)
        .spawn(serve_stdio)?
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

const WORKER_STACK_BYTES: usize = 256 * 1024 * 1024;

fn serve_stdio() -> std::io::Result<()> {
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
            Err(e) => err_resp(0, -32700, format!("parse error: {e}")),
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
    use sloth_core::{BuildOptions, build_source};

    #[test]
    fn second_build_reuses_compiled_wasm() {
        let (r1, q1) = handle_request(WorkerRequest {
            id: 1,
            method: "build".into(),
            params: json!({
                "path": "inline.sloth",
                "rev": 1,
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
        assert_eq!(v1["rev"].as_u64(), Some(1));
        assert!(!v1["parts"].as_array().unwrap().is_empty());

        let (r2, q2) = handle_request(WorkerRequest {
            id: 2,
            method: "build".into(),
            params: json!({
                "path": "inline.sloth",
                "rev": 2,
                "source": "sloth 1.2;\npart Cube2() { box(size: [20mm, 10mm, 10mm]) }\n",
                "out_dir": std::env::temp_dir().join("sloth-engine-test-2").to_string_lossy(),
            }),
        });
        assert!(!q2);
        assert!(r2.error.is_none(), "unexpected error: {:?}", r2.error);
        let v2 = r2.result.unwrap();
        let c2 = v2["wasm_compile_count"].as_u64().unwrap();
        assert_eq!(c2, c1, "second build must not recompile manifold.wasm");
        assert_eq!(v2["rev"].as_u64(), Some(2));
    }

    #[test]
    fn stl_output_is_byte_identical_to_sloth_core() {
        let src = "sloth 1.2;\npart Plate() { box(size: [30mm, 20mm, 5mm]) }\n";
        let core_out = build_source("plate.sloth", src, &BuildOptions::default());
        assert_eq!(core_out.stl_files.len(), 1);
        let expected_bytes = &core_out.stl_files[0].bytes;

        let out_dir = std::env::temp_dir().join("sloth-engine-s6-test");
        let (resp, _) = handle_request(WorkerRequest {
            id: 10,
            method: "build".into(),
            params: json!({
                "path": "plate.sloth",
                "rev": 7,
                "source": src,
                "out_dir": out_dir.to_string_lossy(),
                "options": { "exports": ["stl"] }
            }),
        });
        assert!(resp.error.is_none(), "unexpected error: {:?}", resp.error);
        let stl_path = resp.result.unwrap()["parts"][0]["stl_path"]
            .as_str()
            .unwrap()
            .to_string();
        let worker_bytes = std::fs::read(&stl_path).unwrap();
        assert_eq!(&worker_bytes, expected_bytes, "S6 byte identity mismatch");
    }

    #[test]
    fn check_converts_emoji_offsets_to_utf16() {
        // Error on line 2 after an emoji comment on line 1.
        let src = "sloth 1.2; // 🦥 café\npart P() { box(size: [10, 10, 10]) }\n";
        let (resp, _) = handle_request(WorkerRequest {
            id: 20,
            method: "check".into(),
            params: json!({
                "path": "emoji.sloth",
                "rev": 3,
                "buffers": { "emoji.sloth": src }
            }),
        });
        assert!(resp.error.is_none());
        let v = resp.result.unwrap();
        let diags = v["diagnostics"].as_array().unwrap();
        assert!(!diags.is_empty(), "expected E4012 diagnostic");
        let reported_utf16 = diags[0]["span"]["start"]["offset"].as_u64().unwrap() as usize;
        let expected_utf8 = src.find("10").unwrap();
        let expected_utf16 = src[..expected_utf8].encode_utf16().count();
        assert_eq!(reported_utf16, expected_utf16);
    }

    #[test]
    fn language_metadata_returns_derived_registries() {
        let (resp, _) = handle_request(WorkerRequest {
            id: 30,
            method: "language_metadata".into(),
            params: json!({}),
        });
        assert!(resp.error.is_none());
        let v = resp.result.unwrap();
        assert!(
            v["keywords"]
                .as_array()
                .unwrap()
                .iter()
                .any(|k| k == "param")
        );
        assert!(v["builtins"].as_array().unwrap().len() >= 200);
        assert!(!v["units"].as_array().unwrap().is_empty());
    }
}
