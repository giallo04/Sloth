// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! CLI principale di Sloth conforme alla specifica v1.2 (§14.1 / M-20).

use sloth_core::branding::{COMPILER_NAME, COMPILER_VERSION};
use sloth_core::dfam::DfamConfig;
use sloth_core::limits::LimitsConfig;
use sloth_core::{BuildOptions, KernelChoice, build_source, check_source, format_source};
use sloth_diag::{Diagnostic, Lang, Pos, Report, SourceFile, Span};
use std::collections::{BTreeSet, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn print_usage() {
    eprintln!(
        "{COMPILER_NAME} {COMPILER_VERSION} — Parametric CAD compiler for 3D printing\n\nUSAGE:\n{}\nENV:\n    SLOTH_FORMAT=json     default --format\n    SLOTH_LANG=en|it      default --lang\n    SLOTH_KERNEL=auto|manifold   default --kernel",
        cli_spec::usage_lines()
    );
}

/// Risolve la lingua: flag esplicito > SLOTH_LANG > En.
/// Un valore invalido del flag produce un warning su stderr e ricade su En.
fn resolve_lang(flag: Option<&str>) -> Lang {
    if let Some(s) = flag {
        match Lang::parse(s) {
            Some(l) => return l,
            None => {
                eprintln!("warning: unknown --lang value `{s}`, expected `en` or `it`; using `en`")
            }
        }
    }
    Lang::from_env()
}

fn write_stdout_line(s: &str) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if let Err(e) = out
        .write_all(s.as_bytes())
        .and_then(|()| out.write_all(b"\n"))
        && e.kind() != std::io::ErrorKind::BrokenPipe
    {
        eprintln!("error writing to stdout: {e}");
    }
}

fn emit_diagnostics(file_name: &str, source: &str, report: &Report, json_format: bool, lang: Lang) {
    if json_format {
        if let Ok(s) = serde_json::to_string_pretty(report) {
            write_stdout_line(&s);
        }
        return;
    }
    let sf = SourceFile::new(file_name, source);
    for d in &report.diagnostics {
        eprint!("{}", sf.render_lang(d, lang));
    }
}

fn env_json() -> bool {
    env::var("SLOTH_FORMAT").ok().as_deref() == Some("json")
}

/// Report con un solo errore della CLI (E7002, E8001): non ha una posizione nel
/// sorgente, quindi lo span e' 1:1 sul file. Stesso schema di `check --json`.
fn cli_error_report(code: &str, message: String, file: &str) -> Report {
    let pos = || Pos {
        line: 1,
        col: 1,
        offset: 0,
    };
    let span = Span {
        file: file.to_string(),
        start: pos(),
        end: pos(),
    };
    Report::new(vec![Diagnostic::new(code, message, span)])
}

/// Errore della CLI: testo su stderr, oppure Report JSON su stdout con `--format json`.
fn cli_error(code: &str, message: impl Into<String>, file: &str, json: bool) {
    let message = message.into();
    if !json {
        eprintln!(
            "error[{}]: {message}",
            sloth_diag::display_code(&sloth_diag::canonical_code(code))
        );
        return;
    }
    if let Ok(s) = serde_json::to_string_pretty(&cli_error_report(code, message, file)) {
        println!("{s}");
    }
}
struct ProjectConfig {
    dfam: DfamConfig,
    limits: LimitsConfig,
    kernel: Option<KernelChoice>,
    export: Option<Vec<String>>,
}

fn load_project_config(source_path: &Path) -> Result<ProjectConfig, String> {
    let mut dfam_cfg = DfamConfig::new();
    let mut limits_cfg = LimitsConfig::new();
    let mut kernel_cfg: Option<KernelChoice> = None;
    let mut export_cfg: Option<Vec<String>> = None;
    let candidate = source_path
        .parent()
        .map(|p| p.join("sloth.toml"))
        .filter(|p| p.is_file())
        .or_else(|| {
            let p = PathBuf::from("sloth.toml");
            p.is_file().then_some(p)
        });
    let Some(toml_path) = candidate else {
        return Ok(ProjectConfig {
            dfam: dfam_cfg,
            limits: limits_cfg,
            kernel: None,
            export: None,
        });
    };
    let content = fs::read_to_string(&toml_path)
        .map_err(|e| format!("failed to read `{}`: {e}", toml_path.display()))?;

    enum Section {
        Other,
        Dfam,
        Limits,
        Kernel,
        Export,
    }
    let mut section = Section::Other;

    for line in content.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = match trimmed {
                "[dfam]" => Section::Dfam,
                "[limits]" => Section::Limits,
                "[kernel]" => Section::Kernel,
                "[export]" => Section::Export,
                _ => Section::Other,
            };
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let val = v.trim().trim_matches('"');
            match section {
                Section::Dfam => dfam_cfg.set(k.trim(), val)?,
                Section::Limits => limits_cfg.set(k.trim(), val)?,
                Section::Kernel => match k.trim() {
                    "backend" => {
                        kernel_cfg = Some(KernelChoice::parse(val).ok_or_else(|| {
                            format!("invalid kernel backend `{val}` (expected auto|manifold)")
                        })?)
                    }
                    other => {
                        return Err(format!(
                            "unknown kernel option `{other}` (expected backend)"
                        ));
                    }
                },
                Section::Export => match k.trim() {
                    "formats" => {
                        let mut list = Vec::new();
                        for item in val.split(',') {
                            let it = item.trim();
                            match it {
                                "stl" | "3mf" | "obj" | "ply" | "glb" => list.push(it.to_string()),
                                other => {
                                    return Err(format!(
                                        "unknown export format `{other}` in [export] (expected stl, 3mf, obj, ply, glb or png)"
                                    ));
                                }
                            }
                        }
                        export_cfg = Some(list);
                    }
                    other => {
                        return Err(format!(
                            "unknown export option `{other}` (expected formats)"
                        ));
                    }
                },
                Section::Other => {}
            }
        }
    }
    Ok(ProjectConfig {
        dfam: dfam_cfg,
        limits: limits_cfg,
        kernel: kernel_cfg,
        export: export_cfg,
    })
}

mod bpe;
mod cli_spec;
mod export;
mod patch;
mod progress_ui;
mod tokens;

const CODE_READ_FAILED: &str = "E7002";
const CODE_CLI_CONFIG: &str = "E8001";
const CODE_WRITE_FAILED: &str = "E7003";

fn main() -> ExitCode {
    if let Some(code) = progress_ui::maybe_run() {
        return code;
    }
    // Windows da' solo 1 MB al thread principale: la pipeline gira in un thread dedicato.
    let handle = std::thread::Builder::new()
        .name("sloth-main".into())
        .stack_size(256 * 1024 * 1024)
        .spawn(real_main)
        .expect("impossibile creare il thread principale");
    handle.join().unwrap_or(ExitCode::from(101))
}

/// Opzione globale `--diag-compat 1` (D-14): la toglie dagli argomenti e la applica.
fn take_diag_compat(args: &mut Vec<String>) -> Result<(), String> {
    const USAGE: &str = "`--diag-compat` expects `1`";
    while let Some(i) = args
        .iter()
        .position(|a| a == "--diag-compat" || a.starts_with("--diag-compat="))
    {
        let flag = args.remove(i);
        let value = match flag.split_once('=') {
            Some((_, v)) => v.to_string(),
            None if i < args.len() => args.remove(i),
            None => return Err(USAGE.to_string()),
        };
        if value != "1" {
            return Err(USAGE.to_string());
        }
        sloth_diag::set_diag_compat(true);
    }
    Ok(())
}

fn real_main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if let Err(e) = take_diag_compat(&mut args) {
        eprintln!("{e}");
        return ExitCode::from(2);
    }
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return ExitCode::from(2);
    };

    let default_json = env::var("SLOTH_FORMAT").ok().as_deref() == Some("json");

    if let Some(h) = help_for(cmd)
        && args[1..].iter().any(|a| a == "--help" || a == "-h")
    {
        print!("{h}");
        return ExitCode::SUCCESS;
    }

    match cmd {
        "build" => cmd_build(&args[1..], default_json),
        "check" => cmd_check(&args[1..], default_json),
        "estimate" => cmd_estimate(&args[1..]),
        "preview" => cmd_preview(&args[1..]),
        "fmt" => cmd_fmt(&args[1..]),
        "tokens" => cmd_tokens(&args[1..], default_json),
        "inspect" => cmd_inspect(&args[1..], default_json),
        "idioms" => cmd_idioms(&args[1..], default_json),
        "schema" => cmd_schema(&args[1..]),
        "builtins" => cmd_builtins(&args[1..]),
        "docs" => cmd_docs(&args[1..]),
        "calibrate" => cmd_calibrate(&args[1..]),
        "patch" => cmd_patch(&args[1..]),
        "serve" => cmd_serve(&args[1..]),
        "version" | "--version" | "-V" => {
            println!(
                "{COMPILER_NAME} {COMPILER_VERSION} (kernel: {})",
                sloth_core::default_kernel_name()
            );
            ExitCode::SUCCESS
        }
        "-h" | "--help" | "help" => {
            if let Some(h) = args.get(1).and_then(|c| help_for(c)) {
                print!("{h}");
            } else {
                print_usage();
            }
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("unknown subcommand `{other}`");
            print_usage();
            ExitCode::from(2)
        }
    }
}

/// `--stats`: tempi per fase, passi, picco di triangoli e dimensioni per parte, su stderr.
fn print_stats(out: &sloth_core::BuildOutput) {
    let s = &out.stats;
    eprintln!("stats:");
    eprintln!(
        "  front    {:>9.1} ms  (parse + resolve + typeck)",
        s.front_ms
    );
    eprintln!(
        "  globals  {:>9.1} ms  (top-level evaluation)",
        s.globals_ms
    );
    eprintln!(
        "  parts    {:>9.1} ms  (meshing and analysis, wall clock)",
        s.parts_ms
    );
    eprintln!("  total    {:>9.1} ms", s.total_ms);
    let l = &out.project_report.limits;
    eprintln!(
        "  steps    max {}, peak triangles {}",
        l.max_steps_used, l.peak_triangles
    );
    for p in &out.project_report.parts {
        let ms = out
            .part_stats
            .iter()
            .find(|ps| ps.name == p.file)
            .map(|ps| format!("{:>9.1} ms, ", ps.ms))
            .unwrap_or_default();
        eprintln!(
            "  part {}: {ms}{} triangles, bbox {:.3} x {:.3} x {:.3} mm",
            p.file, p.triangles, p.bbox.size[0], p.bbox.size[1], p.bbox.size[2]
        );
    }
    for ps in &out.part_stats {
        if !out.project_report.parts.iter().any(|p| p.file == ps.name) {
            eprintln!(
                "  target {}: {:>9.1} ms, {} triangles",
                ps.name, ps.ms, ps.triangles
            );
        }
    }
}

fn cmd_build(args: &[String], default_json: bool) -> ExitCode {
    if args.iter().any(|a| a == "--dry-run") {
        let rest: Vec<String> = args.iter().filter(|a| *a != "--dry-run").cloned().collect();
        return cmd_estimate(&rest);
    }
    let mut input: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from("out");
    let mut export_3mf = false;
    let mut export_obj = false;
    let mut export_ply = false;
    let mut export_glb = false;
    let mut export_png = false;
    let mut export_flag = false;
    let mut set_overrides = HashMap::new();
    let mut limit_overrides: Vec<(String, String)> = Vec::new();
    let mut jobs: Option<usize> = None;
    let mut kernel_flag: Option<KernelChoice> = None;
    let mut only: Option<BTreeSet<String>> = None;
    let mut json_format = default_json;
    let mut deny_warnings = false;
    let mut dfam_overrides: Vec<(String, String)> = Vec::new();
    let mut lenient = false;
    let mut allow_open_mesh = false;
    let mut lang_flag: Option<String> = None;
    let mut stats_flag = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "-o" => {
                i += 1;
                let Some(dir) = args.get(i) else {
                    eprintln!("missing directory after `--out`");
                    return ExitCode::from(2);
                };
                out_dir = PathBuf::from(dir);
            }
            "--set" => {
                i += 1;
                let Some(spec) = args.get(i) else {
                    eprintln!("missing `NAME=VALUE` after `--set`");
                    return ExitCode::from(2);
                };
                let Some((k, v)) = spec.split_once('=') else {
                    eprintln!("invalid `--set` argument `{spec}`: expected `NAME=VALUE`");
                    return ExitCode::from(2);
                };
                set_overrides.insert(k.trim().to_string(), v.trim().to_string());
            }
            "--limit" => {
                i += 1;
                let Some(spec) = args.get(i) else {
                    eprintln!("missing `NAME=VALUE` after `--limit`");
                    return ExitCode::from(2);
                };
                let Some((k, v)) = spec.split_once('=') else {
                    eprintln!("invalid `--limit` argument `{spec}`: expected `NAME=VALUE`");
                    return ExitCode::from(2);
                };
                limit_overrides.push((k.trim().to_string(), v.trim().to_string()));
            }
            "--jobs" | "-j" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    eprintln!("missing worker count after `--jobs`");
                    return ExitCode::from(2);
                };
                match val.trim().parse::<usize>() {
                    Ok(n) if n >= 1 => jobs = Some(n),
                    _ => {
                        eprintln!("invalid `--jobs` value `{val}`: expected integer >= 1");
                        return ExitCode::from(2);
                    }
                }
            }
            "--kernel" => {
                i += 1;
                let Some(s) = args.get(i) else {
                    eprintln!("missing `auto|manifold` after `--kernel`");
                    return ExitCode::from(2);
                };
                let Some(c) = KernelChoice::parse(s) else {
                    eprintln!("invalid `--kernel` value `{s}`: expected auto or manifold");
                    return ExitCode::from(2);
                };
                kernel_flag = Some(c);
            }
            "--only" => {
                i += 1;
                let Some(list) = args.get(i) else {
                    eprintln!("missing comma-separated names after `--only`");
                    return ExitCode::from(2);
                };
                let set = only.get_or_insert_with(BTreeSet::new);
                for item in list.split(',') {
                    let trimmed = item.trim();
                    if !trimmed.is_empty() {
                        set.insert(trimmed.to_string());
                    }
                }
            }
            "--format" => {
                i += 1;
                match args.get(i).map(String::as_str) {
                    Some("json") => json_format = true,
                    Some("text") => json_format = false,
                    _ => {
                        eprintln!("`--format` expects `text` or `json`");
                        return ExitCode::from(2);
                    }
                }
            }
            "--lang" => {
                i += 1;
                let Some(s) = args.get(i) else {
                    eprintln!("missing `en|it` after `--lang`");
                    return ExitCode::from(2);
                };
                lang_flag = Some(s.clone());
            }
            "--dfam" => {
                i += 1;
                let Some(spec) = args.get(i) else {
                    eprintln!("missing `CODE=SEVERITY` after `--dfam`");
                    return ExitCode::from(2);
                };
                let Some((k, v)) = spec.split_once('=') else {
                    eprintln!("invalid `--dfam` argument `{spec}`: expected `CODE=SEVERITY`");
                    return ExitCode::from(2);
                };
                dfam_overrides.push((k.trim().to_string(), v.trim().to_string()));
            }
            "--export" => {
                export_flag = true;
                i += 1;
                let Some(list) = args.get(i) else {
                    eprintln!("missing comma-separated formats after `--export`");
                    return ExitCode::from(2);
                };
                for item in list.split(',') {
                    match item.trim() {
                        "stl" => {}
                        "3mf" => export_3mf = true,
                        "obj" => export_obj = true,
                        "ply" => export_ply = true,
                        "glb" => export_glb = true,
                        "png" => export_png = true,
                        other => {
                            eprintln!(
                                "unknown export format `{other}` (expected stl, 3mf, obj, ply, glb or png)"
                            );
                            return ExitCode::from(2);
                        }
                    }
                }
            }
            "--lenient" => lenient = true,
            "--allow-open-mesh" => allow_open_mesh = true,
            "--stats" => stats_flag = true,
            "--deny-warnings" => deny_warnings = true,
            flag if flag.starts_with('-') => {
                eprintln!("unknown flag `{flag}`");
                return ExitCode::from(2);
            }
            path => input = Some(PathBuf::from(path)),
        }
        i += 1;
    }

    let lang = resolve_lang(lang_flag.as_deref());

    let Some(path) = input else {
        eprintln!("missing input `.sloth` file");
        return ExitCode::from(2);
    };

    let project_cfg = match load_project_config(&path) {
        Ok(cfg) => cfg,
        Err(msg) => {
            cli_error(
                CODE_CLI_CONFIG,
                msg,
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(3);
        }
    };

    let ProjectConfig {
        mut dfam,
        mut limits,
        kernel: cfg_kernel,
        export: cfg_export,
    } = project_cfg;

    // sloth.toml [export] vale solo se --export non e' stato dato.
    if !export_flag && let Some(list) = &cfg_export {
        for f in list {
            match f.as_str() {
                "3mf" => export_3mf = true,
                "obj" => export_obj = true,
                "ply" => export_ply = true,
                "glb" => export_glb = true,
                "png" => export_png = true,
                _ => {}
            }
        }
    }

    let env_kernel = match env::var("SLOTH_KERNEL") {
        Ok(s) if !s.trim().is_empty() => match KernelChoice::parse(&s) {
            Some(c) => Some(c),
            None => {
                cli_error(
                    CODE_CLI_CONFIG,
                    format!("invalid SLOTH_KERNEL `{s}` (expected auto|manifold)"),
                    &path.display().to_string(),
                    json_format,
                );
                return ExitCode::from(3);
            }
        },
        _ => None,
    };
    let kernel = kernel_flag
        .or(env_kernel)
        .or(cfg_kernel)
        .unwrap_or_default();

    for (k, v) in &limit_overrides {
        if let Err(msg) = limits.set(k, v) {
            cli_error(
                CODE_CLI_CONFIG,
                msg,
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(3);
        }
    }

    if lenient {
        dfam.set_lenient(true);
    }
    for (k, v) in &dfam_overrides {
        if let Err(msg) = dfam.set(k, v) {
            cli_error(
                CODE_CLI_CONFIG,
                msg,
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(3);
        }
    }
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            cli_error(
                CODE_READ_FAILED,
                format!("failed to read `{}`: {e}", path.display()),
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
    };

    let file_name = path.display().to_string();
    let opts = BuildOptions {
        dry_run: false,
        export_3mf,
        export_obj,
        export_ply,
        export_glb,
        export_png,
        set_overrides,
        only,
        deny_warnings,
        dfam,
        limits,
        jobs,
        kernel,
        allow_open_mesh,
        preview: None,
    };
    let out = build_source(&file_name, &raw, &opts);
    if stats_flag {
        print_stats(&out);
    }

    // Controllo difensivo sul 100% delle parti (BR-02): una parte difettosa non autorizzata
    // da `--allow-open-mesh` blocca l'esportazione di tutte, anche se il core non l'avesse segnalato.
    let defective_unauthorized = out.project_report.parts.iter().any(|p| {
        p.defects != sloth_export::report::DefectCounts::default() && !p.exported_defective
    });
    let exit_code = if out.exit_code == 0 && defective_unauthorized {
        1
    } else {
        out.exit_code
    };
    if exit_code != 0 {
        if json_format {
            if let Ok(s) = out.project_report.to_json_pretty() {
                println!("{s}");
            }
        } else {
            emit_diagnostics(&file_name, &raw, &out.diagnostic_report, false, lang);
            print_part_status(&out);
        }
        if export::has_previous_outputs(&out_dir) {
            eprintln!("{}", export::MSG_STALE_FILES);
        }
        return ExitCode::from(exit_code);
    }

    if let Err(e) = fs::create_dir_all(&out_dir) {
        cli_error(
            CODE_WRITE_FAILED,
            format!(
                "failed to create output directory `{}`: {e}",
                out_dir.display()
            ),
            &out_dir.display().to_string(),
            json_format,
        );
        return ExitCode::from(4);
    }

    let mut to_write: Vec<(String, Vec<u8>)> = Vec::new();
    for stl in &out.stl_files {
        to_write.push((stl.file_name.clone(), stl.bytes.clone()));
    }
    for extra in &out.extra_files {
        to_write.push((extra.file_name.clone(), extra.bytes.clone()));
    }
    if let Ok(rep_json) = out.project_report.to_json_pretty() {
        to_write.push(("report.json".to_string(), rep_json.into_bytes()));
    }
    let tag = export::ir_tag(out.project_report.parts.iter().map(|p| p.ir_hash.as_str()));
    if let Err(e) = export::commit_atomic(&out_dir, &tag, &to_write) {
        cli_error(
            CODE_WRITE_FAILED,
            format!("failed to write `{}`: {}", e.path.display(), e.reason),
            &e.path.display().to_string(),
            json_format,
        );
        return ExitCode::from(4);
    }

    if json_format {
        if let Ok(s) = out.project_report.to_json_pretty() {
            println!("{s}");
        }
    } else {
        emit_diagnostics(&file_name, &raw, &out.diagnostic_report, false, lang);
        for p in &out.project_report.parts {
            println!(
                "{}/{}  (binary, {} triangles, bbox {:.3} x {:.3} x {:.3} mm)",
                out_dir.display(),
                p.file,
                p.triangles,
                p.bbox.size[0],
                p.bbox.size[1],
                p.bbox.size[2]
            );
        }
        for extra in &out.extra_files {
            println!("{}/{}", out_dir.display(), extra.file_name);
        }
        println!("{}/report.json", out_dir.display());
    }

    ExitCode::SUCCESS
}

/// Stato di ogni parte dopo una build fallita (M1 US-05 AC-03): chiusa o difettosa.
fn print_part_status(out: &sloth_core::BuildOutput) {
    if out.project_report.parts.is_empty() {
        return;
    }
    eprintln!("Stato delle parti:");
    for p in &out.project_report.parts {
        let d = &p.defects;
        let total = d.free_edges
            + d.non_manifold_edges
            + d.self_intersections
            + d.degenerate_triangles
            + d.orientation;
        if total == 0 {
            eprintln!("  {}: chiusa", p.name);
        } else {
            eprintln!(
                "  {}: difettosa (bordi liberi {}, non-manifold {}, auto-intersezioni {}, degeneri {}, orientamento {})",
                p.name,
                d.free_edges,
                d.non_manifold_edges,
                d.self_intersections,
                d.degenerate_triangles,
                d.orientation
            );
        }
    }
}

/// Opzioni di `sloth preview` gia' validate.
#[derive(Debug, Clone, PartialEq)]
struct PreviewArgs {
    input: Option<PathBuf>,
    out_dir: PathBuf,
    only: Option<BTreeSet<String>>,
    set_overrides: Vec<(String, String)>,
    request: sloth_export::preview::PreviewRequest,
}

/// Valore in mm da `5`, `5mm`, `-2.5mm`.
fn parse_mm(s: &str) -> Option<f64> {
    let t = s.trim();
    let t = t.strip_suffix("mm").unwrap_or(t).trim();
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// `x=5mm` | `y=-3` | `z=10mm`.
fn parse_cutaway(s: &str) -> Result<sloth_export::preview::Cutaway, String> {
    let (axis, val) = s
        .split_once('=')
        .ok_or_else(|| format!("invalid cutaway `{s}` (expected x|y|z=<mm>)"))?;
    let axis = match axis.trim().to_ascii_lowercase().as_str() {
        "x" => 0,
        "y" => 1,
        "z" => 2,
        other => {
            return Err(format!(
                "invalid cutaway axis `{other}` (expected x, y or z)"
            ));
        }
    };
    let offset = parse_mm(val).ok_or_else(|| format!("invalid cutaway offset `{val}`"))?;
    Ok(sloth_export::preview::Cutaway { axis, offset })
}

fn parse_preview_args(args: &[String]) -> Result<PreviewArgs, String> {
    use sloth_export::preview::{PreviewRequest, View};
    let mut input: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from("out");
    let mut only: Option<BTreeSet<String>> = None;
    let mut set_overrides: Vec<(String, String)> = Vec::new();
    let mut request = PreviewRequest::default();

    let mut i = 0;
    let next = |i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i)
            .cloned()
            .ok_or_else(|| format!("missing value after `{flag}`"))
    };
    while i < args.len() {
        let a = args[i].clone();
        match a.as_str() {
            "--out" | "-o" => out_dir = PathBuf::from(next(&mut i, &a)?),
            "--part" => {
                let v = next(&mut i, &a)?;
                only = Some(
                    v.split(',')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect(),
                );
            }
            "--view" => {
                let v = next(&mut i, &a)?;
                let mut views = Vec::new();
                for item in v.split(',') {
                    views.push(View::parse(item).ok_or_else(|| {
                        format!(
                            "unknown view `{}` (expected iso, front, back, left, right, top, bottom)",
                            item.trim()
                        )
                    })?);
                }
                if views.is_empty() || views.len() > 12 {
                    return Err("`--view` expects between 1 and 12 views".into());
                }
                request.options.views = views;
            }
            "--cutaway" => request.options.cutaway = Some(parse_cutaway(&next(&mut i, &a)?)?),
            "--zoom" => {
                let v = next(&mut i, &a)?;
                let z: f64 = v.parse().map_err(|_| format!("invalid zoom `{v}`"))?;
                if !(z.is_finite() && z > 0.0) {
                    return Err(format!("invalid zoom `{v}` (expected a number > 0)"));
                }
                request.options.zoom = z;
            }
            "--size" => {
                let v = next(&mut i, &a)?;
                let n: usize = v.parse().map_err(|_| format!("invalid size `{v}`"))?;
                if !(16..=2048).contains(&n) {
                    return Err(format!("invalid size `{v}` (expected 16..2048)"));
                }
                request.cell = n;
            }
            "--turntable" => {
                let v = next(&mut i, &a)?;
                let n: u32 = v.parse().map_err(|_| format!("invalid turntable `{v}`"))?;
                if !(1..=360).contains(&n) {
                    return Err(format!("invalid turntable `{v}` (expected 1..360)"));
                }
                request.turntable = n;
            }
            "--smooth" => {
                let v = next(&mut i, &a)?;
                let d: f64 = v.parse().map_err(|_| format!("invalid smooth `{v}`"))?;
                if !(d.is_finite() && (0.0..=89.0).contains(&d)) {
                    return Err(format!("invalid smooth `{v}` (expected 0..89)"));
                }
                request.options.smooth_deg = d;
            }
            "--no-legend" => request.options.legend = false,
            "--set" => {
                let v = next(&mut i, &a)?;
                let (k, val) = v
                    .split_once('=')
                    .ok_or_else(|| format!("invalid `--set {v}` (expected NAME=VALUE)"))?;
                set_overrides.push((k.trim().to_string(), val.trim().to_string()));
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option `{other}` for `preview`"));
            }
            path => input = Some(PathBuf::from(path)),
        }
        i += 1;
    }
    Ok(PreviewArgs {
        input,
        out_dir,
        only,
        set_overrides,
        request,
    })
}

fn cmd_preview(args: &[String]) -> ExitCode {
    let (rest, json_format, lang_flag) = match split_common_flags(args, env_json()) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    let pa = match parse_preview_args(&rest) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    let Some(path) = pa.input else {
        eprintln!("missing input `.sloth` file");
        return ExitCode::from(2);
    };
    let lang = resolve_lang(lang_flag.as_deref());
    let project_cfg = match load_project_config(&path) {
        Ok(cfg) => cfg,
        Err(msg) => {
            cli_error(
                CODE_CLI_CONFIG,
                msg,
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(3);
        }
    };
    let ProjectConfig {
        mut dfam,
        limits,
        kernel: cfg_kernel,
        ..
    } = project_cfg;
    // l'anteprima serve a guardare: le regole DFAM non devono impedirla
    dfam.set_lenient(true);
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            cli_error(
                CODE_READ_FAILED,
                format!("failed to read `{}`: {e}", path.display()),
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
    };
    let file_name = path.display().to_string();
    let opts = BuildOptions {
        dry_run: false,
        export_png: true,
        set_overrides: pa.set_overrides.into_iter().collect(),
        only: pa.only,
        dfam,
        limits,
        kernel: cfg_kernel.unwrap_or_default(),
        allow_open_mesh: true,
        preview: Some(pa.request),
        ..Default::default()
    };
    let out = build_source(&file_name, &raw, &opts);
    if out.exit_code != 0 {
        emit_diagnostics(&file_name, &raw, &out.diagnostic_report, json_format, lang);
        return ExitCode::from(out.exit_code);
    }
    if let Err(e) = fs::create_dir_all(&pa.out_dir) {
        cli_error(
            CODE_WRITE_FAILED,
            format!(
                "failed to create output directory `{}`: {e}",
                pa.out_dir.display()
            ),
            &pa.out_dir.display().to_string(),
            json_format,
        );
        return ExitCode::from(4);
    }
    let mut written = 0usize;
    for f in out
        .extra_files
        .iter()
        .filter(|f| f.file_name.ends_with(".png"))
    {
        let target = pa.out_dir.join(&f.file_name);
        if let Err(e) = fs::write(&target, &f.bytes) {
            cli_error(
                CODE_WRITE_FAILED,
                format!("failed to write `{}`: {e}", target.display()),
                &target.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
        println!("{}", target.display());
        written += 1;
    }
    if written == 0 {
        eprintln!("no preview produced (no part matched?)");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

/// Estrae `--format text|json` e `--lang en|it` da `args` e restituisce gli
/// argomenti rimanenti. `default_json` viene da `SLOTH_FORMAT`.
fn split_common_flags(
    args: &[String],
    default_json: bool,
) -> Result<(Vec<String>, bool, Option<String>), String> {
    let mut rest = Vec::new();
    let mut json = default_json;
    let mut lang: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                i += 1;
                match args.get(i).map(String::as_str) {
                    Some("json") => json = true,
                    Some("text") => json = false,
                    _ => return Err("`--format` expects `text` or `json`".to_string()),
                }
            }
            "--lang" => {
                i += 1;
                match args.get(i) {
                    Some(s) => lang = Some(s.clone()),
                    None => return Err("missing `en|it` after `--lang`".to_string()),
                }
            }
            _ => rest.push(args[i].clone()),
        }
        i += 1;
    }
    Ok((rest, json, lang))
}

fn cmd_estimate(args: &[String]) -> ExitCode {
    let (rest, json_format, lang_flag) = match split_common_flags(args, env_json()) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    let args = &rest[..];
    let mut input: Option<PathBuf> = None;
    let mut set_overrides = HashMap::new();
    let mut limit_overrides: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--set" | "--limit" => {
                let flag = args[i].clone();
                i += 1;
                let Some((k, v)) = args.get(i).and_then(|s| s.split_once('=')) else {
                    eprintln!("`{flag}` expects `NAME=VALUE`");
                    return ExitCode::from(2);
                };
                if flag == "--set" {
                    set_overrides.insert(k.trim().to_string(), v.trim().to_string());
                } else {
                    limit_overrides.push((k.trim().to_string(), v.trim().to_string()));
                }
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown flag `{flag}`");
                return ExitCode::from(2);
            }
            p => input = Some(PathBuf::from(p)),
        }
        i += 1;
    }
    let Some(path) = input else {
        eprintln!("missing input `.sloth` file");
        return ExitCode::from(2);
    };
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            cli_error(
                CODE_READ_FAILED,
                format!("failed to read `{}`: {e}", path.display()),
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
    };
    let cfg = match load_project_config(&path) {
        Ok(c) => c,
        Err(msg) => {
            cli_error(
                CODE_CLI_CONFIG,
                msg,
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(3);
        }
    };
    let mut limits = cfg.limits.clone();
    for (k, v) in &limit_overrides {
        if let Err(e) = limits.set(k, v) {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    }
    let max_cells = limits.max_cells;
    let opts = sloth_core::BuildOptions {
        dry_run: true,
        set_overrides,
        limits,
        ..Default::default()
    };
    let out = sloth_core::build_source(&path.display().to_string(), &raw, &opts);
    let mut over = 0usize;
    for part in &out.estimates {
        println!("part {}:", part.name);
        if part.fields.is_empty() {
            println!("  (nessun field_to_solid)");
        }
        for (n, f) in part.fields.iter().enumerate() {
            let sz: Vec<String> = (0..3)
                .map(|a| format!("{:.2}", f.bbox_max[a] - f.bbox_min[a]))
                .collect();
            println!(
                "  field #{n}: bbox {} mm, cell {:.4} mm, ~{} celle, ~{} triangoli{}",
                sz.join(" x "),
                f.cell,
                f.cells,
                f.est_triangles,
                if f.exceeds_limit {
                    over += 1;
                    format!("  [OLTRE max_cells={max_cells}: E5330]")
                } else {
                    String::new()
                }
            );
        }
    }
    if json_format {
        let file_name = path.display().to_string();
        emit_diagnostics(
            &file_name,
            &raw,
            &out.diagnostic_report,
            true,
            resolve_lang(lang_flag.as_deref()),
        );
    } else {
        for d in &out.diagnostic_report.diagnostics {
            eprintln!("{}: {}", d.code, d.message);
        }
    }
    if over > 0 {
        eprintln!("{over} campo/i oltre `max_cells`: la build darebbe E5330");
        return ExitCode::from(1);
    }
    ExitCode::from(out.exit_code)
}

fn cmd_check(args: &[String], default_json: bool) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut fix = false;
    let mut json_format = default_json;
    let mut deny_warnings = false;
    let mut expand = false;
    let mut stats = false;
    let mut lang_flag: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--fix" => fix = true,
            "--expand" => expand = true,
            "--stats" => stats = true,
            "--deny-warnings" => deny_warnings = true,
            "--format" => {
                i += 1;
                match args.get(i).map(String::as_str) {
                    Some("json") => json_format = true,
                    Some("text") => json_format = false,
                    _ => {
                        eprintln!("`--format` expects `text` or `json`");
                        return ExitCode::from(2);
                    }
                }
            }
            "--lang" => {
                i += 1;
                let Some(s) = args.get(i) else {
                    eprintln!("missing `en|it` after `--lang`");
                    return ExitCode::from(2);
                };
                lang_flag = Some(s.clone());
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown flag `{flag}`");
                return ExitCode::from(2);
            }
            p => input = Some(PathBuf::from(p)),
        }
        i += 1;
    }

    let lang = resolve_lang(lang_flag.as_deref());

    let Some(path) = input else {
        eprintln!("missing input `.sloth` file");
        return ExitCode::from(2);
    };

    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            cli_error(
                CODE_READ_FAILED,
                format!("failed to read `{}`: {e}", path.display()),
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
    };

    let file_name = path.display().to_string();
    let res = check_source(&file_name, &raw, fix, deny_warnings);

    if fix
        && let Some(ref fixed) = res.fixed_source
        && fixed != &raw
    {
        if let Err(e) = fs::write(&path, fixed) {
            cli_error(
                CODE_WRITE_FAILED,
                format!("failed to write fixes to `{}`: {e}", path.display()),
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
        let after = check_source(&file_name, fixed, false, deny_warnings);
        emit_diagnostics(&file_name, fixed, &after.report, json_format, lang);
        return ExitCode::from(after.exit_code);
    }

    emit_diagnostics(&file_name, &raw, &res.report, json_format, lang);
    if stats {
        eprintln!(
            "tokens: lexical {}, bpe_o200k_base {}",
            tokens::count_tokens(&raw),
            bpe::count(&raw)
        );
    }
    if expand && res.report.summary.errors == 0 {
        match sloth_core::expand_source(&file_name, &raw) {
            Ok(s) => print!("{s}"),
            Err(report) => emit_diagnostics(&file_name, &raw, &report, json_format, lang),
        }
    }
    ExitCode::from(res.exit_code)
}

fn cmd_tokens(args: &[String], default_json: bool) -> ExitCode {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut show_items = false;
    let mut top: Option<usize> = None;
    let mut json_format = default_json;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--items" => show_items = true,
            "--top" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<usize>().ok()) {
                    Some(n) => top = Some(n),
                    None => {
                        eprintln!("`--top` expects a number");
                        return ExitCode::from(2);
                    }
                }
            }
            "--format" => {
                i += 1;
                match args.get(i).map(String::as_str) {
                    Some("json") => json_format = true,
                    Some("text") => json_format = false,
                    _ => {
                        eprintln!("`--format` expects `text` or `json`");
                        return ExitCode::from(2);
                    }
                }
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown flag `{flag}`");
                return ExitCode::from(2);
            }
            p => paths.push(PathBuf::from(p)),
        }
        i += 1;
    }
    if paths.is_empty() {
        eprintln!("missing input `.sloth` file or directory");
        return ExitCode::from(2);
    }
    let mut files = Vec::new();
    for p in &paths {
        if let Err(e) = tokens::collect_files(p, &mut files) {
            cli_error(
                CODE_READ_FAILED,
                format!("failed to read `{}`: {e}", p.display()),
                &p.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
    }
    let mut rows = Vec::new();
    for f in &files {
        let src = match fs::read_to_string(f) {
            Ok(s) => s,
            Err(e) => {
                cli_error(
                    CODE_READ_FAILED,
                    format!("failed to read `{}`: {e}", f.display()),
                    &f.display().to_string(),
                    json_format,
                );
                return ExitCode::from(4);
            }
        };
        let total = tokens::count_tokens(&src);
        let mut its = if show_items {
            tokens::items(&src)
        } else {
            Vec::new()
        };
        let bpe_total = bpe::count(&src);
        let tables: Vec<serde_json::Value> = tokens::tables(&src)
            .iter()
            .map(|(line, text)| {
                serde_json::json!({
                    "line": line,
                    "lexical": tokens::count_tokens(text),
                    "bpe_o200k_base": bpe::count(text),
                })
            })
            .collect();
        if let Some(n) = top {
            its.sort_by(|a, b| b.tokens.cmp(&a.tokens).then_with(|| a.name.cmp(&b.name)));
            its.truncate(n);
        }
        rows.push((f.display().to_string(), total, its, bpe_total, tables));
    }
    let grand: usize = rows.iter().map(|r| r.1).sum();
    let grand_bpe: usize = rows.iter().map(|r| r.3).sum();
    if json_format {
        let files_json: Vec<serde_json::Value> = rows
            .iter()
            .map(|(name, total, its, bpe_total, tables)| {
                // `tokens` resta per compatibilita': coincide con `lexical`.
                let mut v = serde_json::json!({
                    "file": name,
                    "tokens": total,
                    "lexical": total,
                    "bpe_o200k_base": bpe_total,
                    "tables": tables,
                });
                if show_items {
                    v["items"] = its
                        .iter()
                        .map(|i| {
                            serde_json::json!({
                                "name": i.name,
                                "tokens": i.tokens,
                                "lexical": i.tokens,
                                "bpe_o200k_base": bpe::count(&i.text),
                            })
                        })
                        .collect();
                }
                v
            })
            .collect();
        let doc = serde_json::json!({
            "files": files_json,
            "total": grand,
            "lexical": grand,
            "bpe_o200k_base": grand_bpe,
        });
        println!("{}", serde_json::to_string_pretty(&doc).unwrap_or_default());
    } else {
        println!(" lexical      bpe");
        for (name, total, its, bpe_total, tables) in &rows {
            println!("{total:>8} {bpe_total:>8}  {name}");
            for it in its {
                println!(
                    "{:>8} {:>8}    {}",
                    it.tokens,
                    bpe::count(&it.text),
                    it.name
                );
            }
            for t in tables {
                println!(
                    "{:>8} {:>8}    rows (line {})",
                    t["lexical"].as_u64().unwrap_or(0),
                    t["bpe_o200k_base"].as_u64().unwrap_or(0),
                    t["line"]
                );
            }
        }
        if rows.len() > 1 {
            println!("{grand:>8} {grand_bpe:>8}  total ({} files)", rows.len());
        }
    }
    ExitCode::SUCCESS
}

fn cmd_idioms(args: &[String], default_json: bool) -> ExitCode {
    let mut dir: Option<PathBuf> = None;
    let mut top = 20usize;
    let mut json_format = default_json;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--top" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<usize>().ok()) {
                    Some(n) => top = n,
                    None => {
                        eprintln!("`--top` expects a number");
                        return ExitCode::from(2);
                    }
                }
            }
            "--format" => {
                i += 1;
                match args.get(i).map(String::as_str) {
                    Some("json") => json_format = true,
                    Some("text") => json_format = false,
                    _ => {
                        eprintln!("`--format` expects `text` or `json`");
                        return ExitCode::from(2);
                    }
                }
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown flag `{flag}`");
                return ExitCode::from(2);
            }
            p => dir = Some(PathBuf::from(p)),
        }
        i += 1;
    }
    let Some(dir) = dir else {
        eprintln!("missing input directory");
        return ExitCode::from(2);
    };
    let mut files = Vec::new();
    let listed = if dir.is_dir() {
        tokens::collect_files(&dir, &mut files)
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "not a directory",
        ))
    };
    if let Err(e) = listed {
        cli_error(
            CODE_READ_FAILED,
            format!("failed to read `{}`: {e}", dir.display()),
            &dir.display().to_string(),
            json_format,
        );
        return ExitCode::from(4);
    }
    files.sort();
    let mut sources = Vec::new();
    let mut unreadable = Vec::new();
    for f in &files {
        match fs::read_to_string(f) {
            Ok(s) => sources.push((f.display().to_string(), s)),
            Err(e) => unreadable.push((f.display().to_string(), e.to_string())),
        }
    }
    let mut report = sloth_core::idioms::mine(&sources);
    report.skipped.extend(unreadable);
    report.idioms.truncate(top);
    if json_format {
        let doc = serde_json::json!({
            "idioms": report.idioms.iter().map(|i| serde_json::json!({
                "shape": i.shape,
                "count": i.count,
                "tokens": i.tokens,
                "explicit_args": i.explicit_args,
                "file": i.example_file,
            })).collect::<Vec<_>>(),
            "skipped": report.skipped.iter().map(|(f, why)| serde_json::json!({
                "file": f,
                "reason": why,
            })).collect::<Vec<_>>(),
            "median_explicit_args": report.median_args,
        });
        println!("{}", serde_json::to_string_pretty(&doc).unwrap_or_default());
    } else {
        println!("   count  tokens  shape");
        for i in &report.idioms {
            println!("{:>8} {:>7}  {}", i.count, i.tokens, i.shape);
        }
        println!("median explicit arguments per call: {}", report.median_args);
        for (f, why) in &report.skipped {
            eprintln!("skipped `{f}`: {why}");
        }
    }
    ExitCode::SUCCESS
}

fn cmd_fmt(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut check_only = false;
    let mut migrate = false;
    let mut compact = false;
    let mut lang_flag: Option<String> = None;
    let mut json_format = env_json();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => check_only = true,
            "--migrate" => migrate = true,
            "--compact" => compact = true,
            "--format" => {
                i += 1;
                match args.get(i).map(String::as_str) {
                    Some("json") => json_format = true,
                    Some("text") => json_format = false,
                    _ => {
                        eprintln!("`--format` expects `text` or `json`");
                        return ExitCode::from(2);
                    }
                }
            }
            "--lang" => {
                i += 1;
                let Some(s) = args.get(i) else {
                    eprintln!("missing `en|it` after `--lang`");
                    return ExitCode::from(2);
                };
                lang_flag = Some(s.clone());
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown flag `{flag}`");
                return ExitCode::from(2);
            }
            p => input = Some(PathBuf::from(p)),
        }
        i += 1;
    }

    let lang = resolve_lang(lang_flag.as_deref());

    let Some(path) = input else {
        eprintln!("missing input `.sloth` file");
        return ExitCode::from(2);
    };

    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            cli_error(
                CODE_READ_FAILED,
                format!("failed to read `{}`: {e}", path.display()),
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
    };

    let file_name = path.display().to_string();
    let formatted = if migrate {
        sloth_core::migrate::migrate_source_with(&file_name, &raw, compact)
    } else {
        format_source(&file_name, &raw)
    };
    match formatted {
        Ok(formatted) => {
            // La migrazione non deve cambiare la geometria: si confrontano gli `ir_hash`.
            if migrate
                && formatted != raw
                && let Ok(before) = sloth_core::ir_hashes(&file_name, &raw)
                && sloth_core::ir_hashes(&file_name, &formatted).ok().as_ref() != Some(&before)
            {
                eprintln!(
                    "`{file_name}`: cannot migrate automatically (the geometry would change); the file is unchanged. Edit by hand and compare `ir_hash`."
                );
                return ExitCode::from(1);
            }
            if check_only {
                if formatted == raw {
                    ExitCode::SUCCESS
                } else {
                    eprintln!("`{}` is not formatted", Path::new(&file_name).display());
                    ExitCode::from(1)
                }
            } else if let Err(e) = fs::write(&path, formatted) {
                cli_error(
                    CODE_WRITE_FAILED,
                    format!("failed to write `{}`: {e}", path.display()),
                    &path.display().to_string(),
                    json_format,
                );
                ExitCode::from(4)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(report) => {
            emit_diagnostics(&file_name, &raw, &report, json_format, lang);
            ExitCode::from(1)
        }
    }
}

/// `sloth patch <file> <addr> <val> [--stdout]`: modifica chirurgica, verificata con `check`.
fn cmd_patch(args: &[String]) -> ExitCode {
    let stdout = args.iter().any(|a| a == "--stdout");
    let pos: Vec<&String> = args.iter().filter(|a| *a != "--stdout").collect();
    let [file, addr, val] = pos[..] else {
        eprintln!("usage: sloth patch <file.sloth> <const.NOME|param.NOME> <valore> [--stdout]");
        return ExitCode::from(2);
    };
    let raw = match fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read `{file}`: {e}");
            return ExitCode::from(4);
        }
    };
    let patched = match patch::apply_patch(&raw, addr, val) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let out = check_source(file, &patched, false, false);
    if out
        .report
        .diagnostics
        .iter()
        .any(|d| d.severity == sloth_diag::Severity::Error)
    {
        eprintln!("la modifica produce errori: file non scritto");
        return ExitCode::from(1);
    }
    if stdout {
        print!("{patched}");
    } else if let Err(e) = fs::write(file, patched) {
        eprintln!("cannot write `{file}`: {e}");
        return ExitCode::from(4);
    }
    ExitCode::SUCCESS
}

fn cmd_schema(args: &[String]) -> ExitCode {
    let mut target = "diagnostic";
    for arg in args {
        match arg.as_str() {
            "diagnostic" | "diagnostics" | "diag" => target = "diagnostic",
            "report" | "reports" => target = "report",
            "inspect" => target = "inspect",
            "-h" | "--help" => {
                eprintln!("usage: sloth schema [diagnostic|report|inspect]");
                return ExitCode::SUCCESS;
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown flag `{flag}`");
                return ExitCode::from(2);
            }
            other => {
                eprintln!("unknown schema target `{other}` (expected `diagnostic` or `report`)");
                return ExitCode::from(2);
            }
        }
    }
    let s = match target {
        "diagnostic" => sloth_diag::schema_json_pretty(),
        "report" => sloth_diag::report_schema_json_pretty(),
        "inspect" => {
            serde_json::to_string_pretty(&sloth_core::inspect::schema()).unwrap_or_default()
        }
        _ => unreachable!(),
    };
    write_stdout_line(&s);
    ExitCode::SUCCESS
}

fn cmd_builtins(args: &[String]) -> ExitCode {
    for arg in args {
        match arg.as_str() {
            "--json" => {}
            "-h" | "--help" => {
                eprintln!("usage: sloth builtins [--json]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument `{other}` (usage: sloth builtins [--json])");
                return ExitCode::from(2);
            }
        }
    }
    match sloth_builtins::docs::registry_json(None) {
        Ok(s) => {
            write_stdout_line(&s);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_docs(args: &[String]) -> ExitCode {
    let usage = "usage: sloth docs [--topic <module>] [--format md|json] [--bundle min|full] [--card] [--grammar gbnf]";
    let mut topic: Option<String> = None;
    let mut bundle: Option<String> = None;
    let mut grammar: Option<String> = None;
    let mut card = false;
    let mut format = "md".to_string();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some(v) = arg.strip_prefix("--topic=") {
            topic = Some(v.to_string());
        } else if let Some(v) = arg.strip_prefix("--format=") {
            format = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--bundle=") {
            bundle = Some(v.to_string());
        } else if let Some(v) = arg.strip_prefix("--grammar=") {
            grammar = Some(v.to_string());
        } else if arg == "--card" {
            card = true;
        } else if arg == "--topic" || arg == "--format" || arg == "--bundle" || arg == "--grammar" {
            i += 1;
            let Some(v) = args.get(i) else {
                eprintln!("`{arg}` needs a value ({usage})");
                return ExitCode::from(2);
            };
            if arg == "--topic" {
                topic = Some(v.clone());
            } else if arg == "--bundle" {
                bundle = Some(v.clone());
            } else if arg == "--grammar" {
                grammar = Some(v.clone());
            } else {
                format = v.clone();
            }
        } else if arg == "-h" || arg == "--help" {
            eprintln!("{usage}");
            return ExitCode::SUCCESS;
        } else {
            eprintln!("unknown argument `{arg}` ({usage})");
            return ExitCode::from(2);
        }
        i += 1;
    }
    if card {
        print!("{}", language_card());
        return ExitCode::SUCCESS;
    }
    if let Some(g) = grammar.as_deref() {
        if g == "gbnf" {
            println!("{}", gbnf_grammar());
            return ExitCode::SUCCESS;
        }
        eprintln!("unknown grammar `{g}` (expected `gbnf`)");
        return ExitCode::from(2);
    }
    if let Some(kind) = bundle.as_deref() {
        return match docs_bundle(kind) {
            Ok(s) => {
                println!("{s}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(2)
            }
        };
    }
    let out = match format.as_str() {
        "md" => sloth_builtins::docs::registry_markdown(topic.as_deref()),
        "json" => sloth_builtins::docs::registry_json(topic.as_deref()),
        other => Err(format!(
            "unknown format `{other}` (expected `md` or `json`)"
        )),
    };
    match out {
        Ok(s) => {
            println!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

/// Bundle di documentazione per LLM (M-37): `min` = guida breve del linguaggio,
/// `full` = guida completa + riferimento dei builtin generato dal registro.
fn docs_bundle(kind: &str) -> Result<String, String> {
    const LANG_MIN: &str = include_str!("../../../docs/language.md");
    const LANG_FULL: &str = include_str!("../../../docs/language-full.md");
    match kind {
        "min" => Ok(LANG_MIN.replace("\r\n", "\n")),
        "full" => {
            let reg = sloth_builtins::docs::registry_markdown(None)?;
            Ok(format!("{}\n\n{}", LANG_FULL.replace("\r\n", "\n"), reg))
        }
        other => Err(format!(
            "unknown bundle `{other}` (expected `min` or `full`)"
        )),
    }
}

/// Language Card (D-24): testo fisso piu' i soli builtin `visible` del registro.
fn language_card() -> String {
    let mut modules: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for sig in sloth_builtins::REGISTRY {
        if sloth_builtins::visibility(sig.name) == sloth_builtins::Visibility::Visible {
            modules.entry(sig.module).or_default().push(sig.name);
        }
    }
    let mut card = LANGUAGE_CARD_HEADER.to_string();
    card.push_str("Builtins:\n");
    for (module, names) in modules {
        card.push_str(&format!("{module}: {}\n", names.join(" ")));
    }
    card
}

const LANGUAGE_CARD_HEADER: &str = r##"# Sloth 2.0 Language Card

Header: `sloth 2.0;` (optional `unit cm;`, default `mm` and `deg`). Bare numbers infer units from context.
Declarations: `param x: Length = 10 in 1..=50;`, `const K = 2;`, `let a = ...;`, `fn f(x: Length) -> Solid { ... }`, `part Main { ... }`.
2.0 Sugar:
- `.at(x, y, z)` / `.at(z: 5)` / `.at(by: v)` -> `.move(by: [x, y, z])`
- `.rot(x: 30).rot(z: 15)` -> `.rotate(by: ...)`
- `.color(#RRGGBB)` / `#RRGGBBAA` -> `.paint(color: hex("#..."))`
- `rows { 1 2 3; 4 5 6 }` -> `[[1, 2, 3], [4, 5, 6]]`
- `sym x { ... }` (`x`/`y`/`z`) -> `symmetric({ ... }, axis: "x")`
- `soft(k) { a + b - c }` / `hard { ... }` -> smooth booleans with radius `k`
- `Field` converts implicitly to `Solid` where `Solid` is expected (`part`, `: Solid`, `Solid + Field`).
- `s.hole(d: 4, at: rows { -10 0; 10 0 })` / `s.hole("M3", at: [[0, 0]], depth?: 5, head?: "counterbore", insert?: true)`
- Deformations `.twist(90)`, `.taper(0.6)`, `.bend(30)`, `.shear(10)`, `.wave(2, 10)` default `center` to bbox center and `over` to axis extent.
- Loops: `for i, x in L { ... }`, `for i in 0..3, j in 0..2 { ... }`, `for i, p in resample(path, 8) { ... }`
Core shapes (centered; `.ground()` puts them on z = 0): `box(size)`, `sphere(r|d)`, `cylinder(h, r:|d:)`, `cone(h, r1, r2)`, `torus(R, r)`, `hull(pts)`, `extrude(shape2, h)`, `revolve(shape2)`, `loft(profiles)`, `sweep(shape2, path)`.
Booleans: `a + b` (union), `a - b` (difference), `intersection([a, b])`.
Repeat (one layout): `s.repeat(6, around: z)`, `s.repeat(4, 3, step: [12, 12])`, `s.repeat(8, along: path)`, `s.repeat(40, on: surf, seed: 1)`, `s.repeat(20, on: sphere(r: 10))`.
Ramps: `tube(path, r: [3, 1@.4, .8])`, `s.fillet([.5, 2], along: z)`, `s.twist(90)`, `s.lattice(8, wall: [1.5, .5])`.
Selectors: `edges: vertical & outer` (`&`, `|`, `-`). Relations: `.on(a.top)`, `.beside(a, gap: 2)`, `.flush(a.left)`, `.centered(on: a)`.
Intent: `.hole(d: 4)` (through, centered), `.hole(M3, at: corners(6)|grid(4, 3)|ring(6, r: 10)|along(path, 5))`, `.pocket(size, depth:)`, `.slot(w, l, depth:)`, `.shell(w, open: top)`.
```sloth
sloth 2.0;
part Plate {
    box(40, 30, 6).hole(M3, at: corners(6)).pocket([12, 8], depth: 3)
}
```
"##;

/// Grammatica GBNF generata dalle tabelle del parser (M4 US-05, `sloth_core::grammar`).
fn gbnf_grammar() -> String {
    let names: Vec<&str> = sloth_builtins::REGISTRY.iter().map(|s| s.name).collect();
    sloth_core::grammar::gbnf(&names, &sloth_builtins::docs::modules())
}

/// Sorgente `.sloth` di calibrazione: fori a diametro crescente, perni,
/// ponti a luce crescente e sbalzi a angolo crescente (M-17).
fn calibrate_source(printer: &str) -> String {
    let mut o = String::new();
    o.push_str("sloth 1.2;\n\n");
    o.push_str("meta {\n    title: \"Calibrazione stampante\",\n    intent: \"Fori, perni, ponti e sbalzi per tarare le tolleranze\",\n    author: \"sloth calibrate\"\n};\n\n");
    o.push_str(&format!(
        "process {{\n    printer: \"{printer}\",\n    material: \"pla\",\n    quality: \"standard\"\n}};\n\n"
    ));
    // Fori: piastra con 6 fori da 3.0 a 4.0 mm (passo 0.2 mm).
    o.push_str("part CalibHoles() {\n    let base = box([66mm, 14mm, 4mm], align: \"bottom\");\n    let h0 = move(cylinder(h: 4mm, d: 3.0mm), [-25mm, 0mm, 0mm]);\n");
    let mut expr = String::from("    base - h0");
    for k in 1..6 {
        let d = 3.0 + 0.2 * k as f64;
        let x = -25.0 + 10.0 * k as f64;
        o.push_str(&format!(
            "    let h{k} = move(cylinder(h: 4mm, d: {d:.1}mm), [{x:.0}mm, 0mm, 0mm]);\n"
        ));
        expr.push_str(&format!(" - h{k}"));
    }
    o.push_str(&expr);
    o.push_str("\n}\n\n");
    // Perni: 6 cilindri da 3.0 a 4.0 mm su base.
    o.push_str("part CalibPegs() {\n    let base = box([66mm, 14mm, 2mm], align: \"bottom\");\n    let p0 = move(cylinder(h: 8mm, d: 3.0mm), [-25mm, 0mm, 2mm]);\n");
    let mut expr = String::from("    base + p0");
    for k in 1..6 {
        let d = 3.0 + 0.2 * k as f64;
        let x = -25.0 + 10.0 * k as f64;
        o.push_str(&format!(
            "    let p{k} = move(cylinder(h: 8mm, d: {d:.1}mm), [{x:.0}mm, 0mm, 2mm]);\n"
        ));
        expr.push_str(&format!(" + p{k}"));
    }
    o.push_str(&expr);
    o.push_str("\n}\n\n");
    // Ponti: due pilastri con luce crescente 2, 4, 6, 8, 10 mm.
    o.push_str(
        "part CalibBridges() {\n    let base = box([70mm, 10mm, 2mm], align: \"bottom\");\n",
    );
    let mut expr = String::from("    base");
    let mut x = -32.0_f64;
    for (k, gap) in [2.0_f64, 4.0, 6.0, 8.0, 10.0].iter().enumerate() {
        let cx = x + 1.5 + gap / 2.0;
        o.push_str(&format!(
            "    let b{k}a = move(box([3mm, 8mm, 8mm], align: \"bottom\"), [{:.1}mm, 0mm, 2mm]);\n    let b{k}b = move(box([3mm, 8mm, 8mm], align: \"bottom\"), [{:.1}mm, 0mm, 2mm]);\n    let b{k}c = move(box([{:.1}mm, 8mm, 1mm], align: \"bottom\"), [{:.1}mm, 0mm, 9mm]);\n",
            x, x + 3.0 + gap, gap + 6.0, cx
        ));
        expr.push_str(&format!(" + b{k}a + b{k}b + b{k}c"));
        x += gap + 8.0;
    }
    o.push_str(&expr);
    o.push_str("\n}\n\n");
    // Sbalzi: lastre inclinate a 20, 30, 40, 50, 60 gradi rispetto alla verticale.
    o.push_str(
        "part CalibOverhangs() {\n    let base = box([70mm, 14mm, 2mm], align: \"bottom\");\n",
    );
    let mut expr = String::from("    base");
    for (k, a) in [20.0_f64, 30.0, 40.0, 50.0, 60.0].iter().enumerate() {
        let x = -28.0 + 14.0 * k as f64;
        o.push_str(&format!(
            "    let o{k} = move(rotate(box([10mm, 10mm, 2mm], align: \"bottom\"), by: [0deg, {a:.0}deg, 0deg]), [{x:.0}mm, 0mm, 2mm]);\n"
        ));
        expr.push_str(&format!(" + o{k}"));
    }
    o.push_str(&expr);
    o.push_str("\n}\n");
    o
}

fn cmd_calibrate(args: &[String]) -> ExitCode {
    let usage = "usage: sloth calibrate [--printer <id>] [--out <file.sloth>]";
    let mut printer = "bambu-a1".to_string();
    let mut out = "calibrate.sloth".to_string();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--printer" | "--out" | "-o" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("`{arg}` needs a value ({usage})");
                    return ExitCode::from(2);
                };
                if arg == "--printer" {
                    printer = v.clone();
                } else {
                    out = v.clone();
                }
            }
            "-h" | "--help" => {
                eprintln!("{usage}");
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("unknown argument `{arg}` ({usage})");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    match std::fs::write(&out, calibrate_source(&printer)) {
        Ok(()) => {
            println!("wrote {out} (build it with `sloth build {out}`)");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write `{out}`: {e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_serve(args: &[String]) -> ExitCode {
    let bin_name = if cfg!(windows) {
        "sloth-serve.exe"
    } else {
        "sloth-serve"
    };
    let mut searched = Vec::new();
    let mut candidate: Option<PathBuf> = None;

    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        searched.push(dir.display().to_string());
        let p = dir.join(bin_name);
        if p.is_file() {
            candidate = Some(p);
        }
    }

    if candidate.is_none()
        && let Ok(path_var) = env::var("PATH")
    {
        for dir in env::split_paths(&path_var) {
            let p = dir.join(bin_name);
            if p.is_file() {
                candidate = Some(p);
                break;
            }
        }
        searched.push("PATH".to_string());
    }

    let Some(bin) = candidate else {
        eprintln!(
            "sloth-serve non trovato (cercato in {}). Compila con `cargo build --release -p sloth-serve`.",
            searched.join(", ")
        );
        return ExitCode::from(127);
    };

    match std::process::Command::new(&bin).args(args).status() {
        Ok(st) => match st.code() {
            Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
            None => ExitCode::from(1),
        },
        Err(e) => {
            eprintln!("cannot start `{}`: {e}", bin.display());
            ExitCode::from(1)
        }
    }
}

fn cmd_inspect(args: &[String], default_json: bool) -> ExitCode {
    let (rest, json_format, lang_flag) = match split_common_flags(args, default_json) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    let lang = resolve_lang(lang_flag.as_deref());
    let args = &rest[..];
    let mut input: Option<PathBuf> = None;
    let mut parts_filter: Option<Vec<String>> = None;
    let mut contacts = false;
    let mut set_overrides = HashMap::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--part" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    eprintln!("`--part` expects a comma-separated list of part names");
                    return ExitCode::from(2);
                };
                parts_filter = Some(
                    val.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
            }
            "--contacts" => contacts = true,
            "--set" => {
                i += 1;
                let Some((k, v)) = args.get(i).and_then(|s| s.split_once('=')) else {
                    eprintln!("`--set` expects `NAME=VALUE`");
                    return ExitCode::from(2);
                };
                set_overrides.insert(k.trim().to_string(), v.trim().to_string());
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown flag `{flag}`");
                return ExitCode::from(2);
            }
            pos => {
                if input.is_some() {
                    eprintln!("unexpected argument `{pos}`");
                    return ExitCode::from(2);
                }
                input = Some(PathBuf::from(pos));
            }
        }
        i += 1;
    }

    let Some(path) = input else {
        eprintln!("missing input `.sloth` file");
        return ExitCode::from(2);
    };
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            cli_error(
                CODE_READ_FAILED,
                format!("cannot read `{}`: {e}", path.display()),
                &path.display().to_string(),
                json_format,
            );
            return ExitCode::from(4);
        }
    };
    let file_name = path.display().to_string();
    let opts = BuildOptions {
        allow_open_mesh: true,
        set_overrides,
        ..Default::default()
    };
    let mut out = build_source(&file_name, &raw, &opts);
    // `inspect` never exports files: rewrite SLO-W9900 so it does not claim an export occurred.
    for d in &mut out.diagnostic_report.diagnostics {
        if d.code == "SLO-W9900" {
            d.message = d
                .message
                .replace(
                    "exported a defective mesh for",
                    "defective mesh inspected for",
                )
                .replace("at your request", "(no file was exported)");
            d.help = "mesh defect detected during inspection; no file was exported".to_string();
        }
    }
    if out.exit_code != 0 {
        if json_format {
            if let Ok(s) = out.project_report.to_json_pretty() {
                println!("{s}");
            }
        } else {
            emit_diagnostics(&file_name, &raw, &out.diagnostic_report, false, lang);
        }
        return ExitCode::from(out.exit_code);
    }

    let all_parts = &out.project_report.parts;
    if let Some(ref wanted) = parts_filter {
        let available: Vec<&str> = all_parts.iter().map(|p| p.name.as_str()).collect();
        for w in wanted {
            if !available.contains(&w.as_str()) {
                cli_error(
                    CODE_CLI_CONFIG,
                    format!(
                        "part `{w}` not found; available parts: {}",
                        if available.is_empty() {
                            "(none)".to_string()
                        } else {
                            available.join(", ")
                        }
                    ),
                    &file_name,
                    json_format,
                );
                return ExitCode::from(2);
            }
        }
    }

    let selected: Vec<_> = all_parts
        .iter()
        .filter(|p| {
            parts_filter
                .as_ref()
                .is_none_or(|w| w.iter().any(|n| n == &p.name))
        })
        .collect();

    // Mesh in memoria dai file STL gia' costruiti (nessuna scrittura su disco).
    let meshes: Vec<_> = selected
        .iter()
        .filter_map(|p| {
            let f = out
                .stl_files
                .iter()
                .find(|f| f.file_name == format!("{}.stl", p.name))?;
            Some((p.name.clone(), sloth_core::inspect::decode_stl(&f.bytes)?))
        })
        .collect();
    let part_rows: Vec<serde_json::Value> = meshes
        .iter()
        .map(|(n, m)| sloth_core::inspect::inspect_part(n, m))
        .collect();
    let mut contact_rows: Vec<serde_json::Value> = Vec::new();
    if contacts {
        for idx in 0..meshes.len() {
            for jdx in (idx + 1)..meshes.len() {
                let c = sloth_core::inspect::classify_contact(&meshes[idx].1, &meshes[jdx].1);
                contact_rows.push(sloth_core::inspect::contact_row(
                    &meshes[idx].0,
                    &meshes[jdx].0,
                    &c,
                    None,
                ));
            }
        }
    }

    if json_format {
        let payload = serde_json::json!({
            "schema": sloth_core::inspect::SCHEMA_ID,
            "file": file_name,
            "parts": part_rows,
            "contacts": contact_rows,
        });
        if let Ok(s) = serde_json::to_string_pretty(&payload) {
            println!("{s}");
        }
    } else {
        for r in &part_rows {
            println!(
                "part {}: bbox={} mm, vol={} mm3, components={}, holes={}, min_thickness={}",
                r["name"].as_str().unwrap_or(""),
                r["bbox"]["size"],
                r["volume_mm3"],
                r["components"],
                r["holes"].as_array().map_or(0, Vec::len),
                r["min_thickness"]["mm"]
            );
        }
        for c in &contact_rows {
            println!(
                "contact {} <-> {}: {} (gap={} mm, overlap={} mm3)",
                c["a"].as_str().unwrap_or(""),
                c["b"].as_str().unwrap_or(""),
                c["relation"].as_str().unwrap_or(""),
                c["gap_mm"],
                c["overlap_mm3"]
            );
        }
    }
    ExitCode::SUCCESS
}

/// Testo di `sloth <cmd> --help`, generato da `cli_spec::COMMANDS` (M-62, M0 US-04).
fn help_for(cmd: &str) -> Option<String> {
    cli_spec::render_help(cmd)
}

#[cfg(test)]
mod m41c3_tests {
    use super::*;

    fn cfg_in(name: &str, toml: &str) -> Result<ProjectConfig, String> {
        let dir = env::temp_dir().join(format!("sloth_m41c3_{name}_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("sloth.toml"), toml).unwrap();
        let r = load_project_config(&dir.join("a.sloth"));
        let _ = fs::remove_dir_all(&dir);
        r
    }

    #[test]
    fn m41c3_toml_export_formats_are_parsed() {
        let c = cfg_in("ok", "[export]\nformats = \"3mf, obj\"\n")
            .ok()
            .unwrap();
        assert_eq!(c.export, Some(vec!["3mf".to_string(), "obj".to_string()]));
    }

    #[test]
    fn m41c3_toml_without_export_is_none() {
        let c = cfg_in("none", "[kernel]\nbackend = \"auto\"\n")
            .ok()
            .unwrap();
        assert_eq!(c.export, None);
    }

    #[test]
    fn m41c3_toml_unknown_export_format_is_an_error() {
        let e = cfg_in("bad", "[export]\nformats = \"step\"\n")
            .err()
            .unwrap();
        assert!(e.contains("unknown export format `step`"), "{e}");
    }

    #[test]
    fn m41c3_toml_unknown_export_option_is_an_error() {
        let e = cfg_in("opt", "[export]\nfoo = \"x\"\n").err().unwrap();
        assert!(e.contains("unknown export option `foo`"), "{e}");
    }
}
#[cfg(test)]
mod m16c_preview_tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn preview_args_defaults() {
        let p = parse_preview_args(&v(&["a.sloth"])).unwrap();
        assert_eq!(p.input, Some(PathBuf::from("a.sloth")));
        assert_eq!(p.out_dir, PathBuf::from("out"));
        assert!(p.only.is_none());
        assert_eq!(p.request.cell, 400);
        assert_eq!(p.request.turntable, 0);
    }

    #[test]
    fn preview_args_full() {
        let p = parse_preview_args(&v(&[
            "a.sloth",
            "--part",
            "A,B",
            "--view",
            "front,bottom",
            "--cutaway",
            "z=5mm",
            "--zoom",
            "2",
            "--size",
            "256",
            "--turntable",
            "8",
            "--smooth",
            "0",
            "--no-legend",
            "--set",
            "w=3",
            "-o",
            "pv",
        ]))
        .unwrap();
        assert_eq!(p.out_dir, PathBuf::from("pv"));
        assert_eq!(p.only.unwrap().len(), 2);
        assert_eq!(p.request.options.views.len(), 2);
        assert_eq!(p.request.options.zoom, 2.0);
        assert_eq!(p.request.cell, 256);
        assert_eq!(p.request.turntable, 8);
        assert!(!p.request.options.legend);
        assert_eq!(p.request.options.smooth_deg, 0.0);
        assert_eq!(p.set_overrides, vec![("w".to_string(), "3".to_string())]);
        let c = p.request.options.cutaway.unwrap();
        assert_eq!((c.axis, c.offset), (2, 5.0));
    }

    #[test]
    fn preview_args_reject_bad_values() {
        for bad in [
            v(&["a.sloth", "--view", "sideways"]),
            v(&["a.sloth", "--zoom", "0"]),
            v(&["a.sloth", "--zoom", "x"]),
            v(&["a.sloth", "--size", "4"]),
            v(&["a.sloth", "--size", "5000"]),
            v(&["a.sloth", "--turntable", "0"]),
            v(&["a.sloth", "--turntable", "999"]),
            v(&["a.sloth", "--cutaway", "w=1"]),
            v(&["a.sloth", "--cutaway", "z"]),
            v(&["a.sloth", "--smooth", "120"]),
            v(&["a.sloth", "--set", "novalue"]),
            v(&["a.sloth", "--bogus"]),
            v(&["a.sloth", "--out"]),
        ] {
            assert!(parse_preview_args(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn mm_values_parse() {
        assert_eq!(parse_mm("5mm"), Some(5.0));
        assert_eq!(parse_mm(" -2.5 "), Some(-2.5));
        assert_eq!(parse_mm("abc"), None);
        assert_eq!(parse_mm("inf"), None);
    }
}

#[cfg(test)]
mod cli_error_tests {
    use super::*;

    #[test]
    fn cli_error_report_has_code_help_and_one_error() {
        let r = cli_error_report(
            CODE_READ_FAILED,
            "failed to read `x.sloth`".into(),
            "x.sloth",
        );
        assert_eq!(r.summary.errors, 1);
        assert_eq!(r.diagnostics.len(), 1);
        assert_eq!(r.diagnostics[0].code, "SLO-E7002");
        assert!(!r.diagnostics[0].help.is_empty());
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("SLO-E7002"), "{json}");
    }

    #[test]
    fn cli_error_report_config_code() {
        let r = cli_error_report(
            CODE_CLI_CONFIG,
            "invalid SLOTH_KERNEL `x`".into(),
            "a.sloth",
        );
        assert_eq!(r.diagnostics[0].code, "SLO-E8001");
        assert!(!r.diagnostics[0].help.is_empty());
    }
}
