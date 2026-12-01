//! CLI principale di Forma conforme alla specifica v1.2 (§14.1 / M-20).

use forma_core::branding::{COMPILER_NAME, COMPILER_VERSION};
use forma_core::dfam::DfamConfig;
use forma_core::limits::LimitsConfig;
use forma_core::{BuildOptions, KernelChoice, build_source, check_source, format_source};
use forma_diag::{Lang, Report, SourceFile};
use std::collections::{BTreeSet, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn print_usage() {
    eprintln!(
        "\
{COMPILER_NAME} {COMPILER_VERSION} — Parametric CAD compiler for 3D printing

USAGE:
    forma build <file.forma> [--set k=v]... [--limit k=v]... [--jobs <N>] [--kernel auto|manifold] [--only Name,...] [--out <dir>] [--format text|json] [--lang en|it] [--deny-warnings] [--dfam P0008=warning]... [--lenient] [--allow-open-mesh] [--export stl,3mf,obj,ply,png]
    forma check <file.forma> [--fix] [--format text|json] [--lang en|it] [--deny-warnings]
    forma estimate <file.forma> [--set N=V] [--limit N=V]   (stima celle/triangoli, = build --dry-run)
    forma fmt <file.forma> [--check] [--lang en|it]
    forma schema [diagnostic|report]
    forma builtins [--json]
    forma docs [--topic <module>] [--format md|json]
    forma version

ENV:
    FORMA_FORMAT=json     default --format
    FORMA_LANG=en|it      default --lang
    FORMA_KERNEL=auto|manifold   default --kernel
"
    );
}

/// Risolve la lingua: flag esplicito > FORMA_LANG > En.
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

fn emit_diagnostics(file_name: &str, source: &str, report: &Report, json_format: bool, lang: Lang) {
    if json_format {
        if let Ok(s) = serde_json::to_string_pretty(report) {
            println!("{s}");
        }
        return;
    }
    let sf = SourceFile::new(file_name, source);
    for d in &report.diagnostics {
        eprint!("{}", sf.render_lang(d, lang));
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
        .map(|p| p.join("forma.toml"))
        .filter(|p| p.is_file())
        .or_else(|| {
            let p = PathBuf::from("forma.toml");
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

mod progress_ui;

fn main() -> ExitCode {
    if let Some(code) = progress_ui::maybe_run() {
        return code;
    }
    // Windows da' solo 1 MB al thread principale: la pipeline gira in un thread dedicato.
    let handle = std::thread::Builder::new()
        .name("forma-main".into())
        .stack_size(256 * 1024 * 1024)
        .spawn(real_main)
        .expect("impossibile creare il thread principale");
    handle.join().unwrap_or(ExitCode::from(101))
}

fn real_main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return ExitCode::from(2);
    };

    let default_json = env::var("FORMA_FORMAT").ok().as_deref() == Some("json");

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
        "fmt" => cmd_fmt(&args[1..]),
        "schema" => cmd_schema(&args[1..]),
        "builtins" => cmd_builtins(&args[1..]),
        "docs" => cmd_docs(&args[1..]),
        "version" | "--version" | "-V" => {
            println!(
                "{COMPILER_NAME} {COMPILER_VERSION} (kernel: {})",
                forma_core::default_kernel_name()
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
fn print_stats(out: &forma_core::BuildOutput) {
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
        eprintln!(
            "  part {}: {} triangles, bbox {:.3} x {:.3} x {:.3} mm",
            p.file, p.triangles, p.bbox.size[0], p.bbox.size[1], p.bbox.size[2]
        );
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
        eprintln!("missing input `.forma` file");
        return ExitCode::from(2);
    };

    let project_cfg = match load_project_config(&path) {
        Ok(cfg) => cfg,
        Err(msg) => {
            eprintln!("error[FRM-E8001]: {msg}");
            return ExitCode::from(3);
        }
    };

    let ProjectConfig {
        mut dfam,
        mut limits,
        kernel: cfg_kernel,
        export: cfg_export,
    } = project_cfg;

    // forma.toml [export] vale solo se --export non e' stato dato.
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

    let env_kernel = match env::var("FORMA_KERNEL") {
        Ok(s) if !s.trim().is_empty() => match KernelChoice::parse(&s) {
            Some(c) => Some(c),
            None => {
                eprintln!(
                    "error[FRM-E8001]: invalid FORMA_KERNEL `{s}` (expected auto|manifold)"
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
            eprintln!("error[FRM-E8001]: {msg}");
            return ExitCode::from(3);
        }
    }

    if lenient {
        dfam.set_lenient(true);
    }
    for (k, v) in &dfam_overrides {
        if let Err(msg) = dfam.set(k, v) {
            eprintln!("error[FRM-E8001]: {msg}");
            return ExitCode::from(3);
        }
    }
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error[FRM-E7002]: failed to read `{}`: {e}", path.display());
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
    };
    let out = build_source(&file_name, &raw, &opts);
    if stats_flag {
        print_stats(&out);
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

    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!(
            "error[FRM-E7001]: failed to create output directory `{}`: {e}",
            out_dir.display()
        );
        return ExitCode::from(4);
    }

    for stl in &out.stl_files {
        let stl_path = out_dir.join(&stl.file_name);
        if let Err(e) = fs::write(&stl_path, &stl.bytes) {
            eprintln!(
                "error[FRM-E7001]: failed to write `{}`: {e}",
                stl_path.display()
            );
            return ExitCode::from(4);
        }
    }

    for extra in &out.extra_files {
        let extra_path = out_dir.join(&extra.file_name);
        if let Err(e) = fs::write(&extra_path, &extra.bytes) {
            eprintln!(
                "error[FRM-E7001]: failed to write `{}`: {e}",
                extra_path.display()
            );
            return ExitCode::from(4);
        }
    }

    let report_path = out_dir.join("report.json");
    if let Ok(rep_json) = out.project_report.to_json_pretty()
        && let Err(e) = fs::write(&report_path, &rep_json)
    {
        eprintln!(
            "error[FRM-E7001]: failed to write `{}`: {e}",
            report_path.display()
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

fn cmd_estimate(args: &[String]) -> ExitCode {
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
        eprintln!("missing input `.forma` file");
        return ExitCode::from(2);
    };
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error[FRM-E7002]: failed to read `{}`: {e}", path.display());
            return ExitCode::from(4);
        }
    };
    let cfg = match load_project_config(&path) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("error[FRM-E8001]: {msg}");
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
    let opts = forma_core::BuildOptions {
        dry_run: true,
        set_overrides,
        limits,
        ..Default::default()
    };
    let out = forma_core::build_source(&path.display().to_string(), &raw, &opts);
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
    for d in &out.diagnostic_report.diagnostics {
        eprintln!("{}: {}", d.code, d.message);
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
    let mut lang_flag: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--fix" => fix = true,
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
        eprintln!("missing input `.forma` file");
        return ExitCode::from(2);
    };

    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error[FRM-E7002]: failed to read `{}`: {e}", path.display());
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
            eprintln!(
                "error[FRM-E7001]: failed to write fixes to `{}`: {e}",
                path.display()
            );
            return ExitCode::from(4);
        }
        let after = check_source(&file_name, fixed, false, deny_warnings);
        emit_diagnostics(&file_name, fixed, &after.report, json_format, lang);
        return ExitCode::from(after.exit_code);
    }

    emit_diagnostics(&file_name, &raw, &res.report, json_format, lang);
    ExitCode::from(res.exit_code)
}

fn cmd_fmt(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut check_only = false;
    let mut lang_flag: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => check_only = true,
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
        eprintln!("missing input `.forma` file");
        return ExitCode::from(2);
    };

    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error[FRM-E7002]: failed to read `{}`: {e}", path.display());
            return ExitCode::from(4);
        }
    };

    let file_name = path.display().to_string();
    match format_source(&file_name, &raw) {
        Ok(formatted) => {
            if check_only {
                if formatted == raw {
                    ExitCode::SUCCESS
                } else {
                    eprintln!("`{}` is not formatted", Path::new(&file_name).display());
                    ExitCode::from(1)
                }
            } else if let Err(e) = fs::write(&path, formatted) {
                eprintln!(
                    "error[FRM-E7001]: failed to write `{}`: {e}",
                    path.display()
                );
                ExitCode::from(4)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(report) => {
            emit_diagnostics(&file_name, &raw, &report, false, lang);
            ExitCode::from(1)
        }
    }
}

fn cmd_schema(args: &[String]) -> ExitCode {
    let mut target = "diagnostic";
    for arg in args {
        match arg.as_str() {
            "diagnostic" | "diagnostics" | "diag" => target = "diagnostic",
            "report" | "reports" => target = "report",
            "-h" | "--help" => {
                eprintln!("usage: forma schema [diagnostic|report]");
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
        "diagnostic" => forma_diag::schema_json_pretty(),
        "report" => forma_diag::report_schema_json_pretty(),
        _ => unreachable!(),
    };
    println!("{s}");
    ExitCode::SUCCESS
}

fn cmd_builtins(args: &[String]) -> ExitCode {
    for arg in args {
        match arg.as_str() {
            "--json" => {}
            "-h" | "--help" => {
                eprintln!("usage: forma builtins [--json]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument `{other}` (usage: forma builtins [--json])");
                return ExitCode::from(2);
            }
        }
    }
    match forma_builtins::docs::registry_json(None) {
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

fn cmd_docs(args: &[String]) -> ExitCode {
    let usage = "usage: forma docs [--topic <module>] [--format md|json]";
    let mut topic: Option<String> = None;
    let mut format = "md".to_string();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some(v) = arg.strip_prefix("--topic=") {
            topic = Some(v.to_string());
        } else if let Some(v) = arg.strip_prefix("--format=") {
            format = v.to_string();
        } else if arg == "--topic" || arg == "--format" {
            i += 1;
            let Some(v) = args.get(i) else {
                eprintln!("`{arg}` needs a value ({usage})");
                return ExitCode::from(2);
            };
            if arg == "--topic" {
                topic = Some(v.clone());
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
    let out = match format.as_str() {
        "md" => forma_builtins::docs::registry_markdown(topic.as_deref()),
        "json" => forma_builtins::docs::registry_json(topic.as_deref()),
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

/// Testo di `forma <cmd> --help` (M-62 debito CLI).
fn help_for(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "build" => {
            "forma build <file.forma> [options]\n\nCompila le parti del file ed esporta STL.\n\nOpzioni:\n  -o, --out <dir>        cartella di output (default: out)\n  --set NAME=VALUE       sovrascrive un `param`\n  --limit NAME=VALUE     sovrascrive un limite (max_steps, max_triangles, max_cells, ...)\n  -j, --jobs <n>         numero di worker\n  --export <formati>     stl, 3mf, obj, ply\n  --lenient              export permissivo\n  --allow-open-mesh      esporta anche mesh non chiuse\n  --stats                tempi per fase e picco triangoli su stderr\n  --deny-warnings        i warning diventano errori\n  --dry-run              solo stima (come `forma estimate`)\n  -h, --help             mostra questo aiuto\n"
        }
        "check" => {
            "forma check <file.forma> [options]\n\nControlla il file senza costruire la geometria.\n\nOpzioni:\n  --fix                  applica le correzioni automatiche\n  --deny-warnings        i warning diventano errori\n  --format text|json     formato dei diagnostici\n  --lang en|it           lingua dei messaggi\n  -h, --help             mostra questo aiuto\n"
        }
        "estimate" => {
            "forma estimate <file.forma> [options]\n\nStima bbox, celle e triangoli di ogni `field_to_solid` senza meshing\ne segnala i campi oltre `max_cells` (E5330).\n\nOpzioni:\n  --set NAME=VALUE       sovrascrive un `param`\n  --limit NAME=VALUE     sovrascrive un limite\n  -h, --help             mostra questo aiuto\n"
        }
        "fmt" => {
            "forma fmt <file.forma>\n\nFormatta il sorgente.\n\n  -h, --help             mostra questo aiuto\n"
        }
        "schema" => {
            "forma schema\n\nStampa lo schema JSON dei report.\n\n  -h, --help             mostra questo aiuto\n"
        }
        "builtins" => {
            "forma builtins [--json]\n\nElenca i builtin registrati.\n\n  -h, --help             mostra questo aiuto\n"
        }
        "docs" => {
            "forma docs [nome]\n\nMostra la documentazione dei builtin e dei diagnostici.\n\n  -h, --help             mostra questo aiuto\n"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod m41c3_tests {
    use super::*;

    fn cfg_in(name: &str, toml: &str) -> Result<ProjectConfig, String> {
        let dir = env::temp_dir().join(format!("forma_m41c3_{name}_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("forma.toml"), toml).unwrap();
        let r = load_project_config(&dir.join("a.forma"));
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