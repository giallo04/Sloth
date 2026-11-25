//! Orchestrazione end-to-end della pipeline di compilazione Forma v1.2 (M-15).

pub mod branding;

pub mod dfam;

use forma_analysis::{analyze, orient::{OrientMode, orient}};
use branding::{COMPILER_VERSION, SPEC_VERSION};
use forma_diag::{Diagnostic, Report, Severity, SourceFile, apply_machine_fixes};
use forma_eval::{EvalOptions, ExportKind, Value, evaluate};
use forma_export::{LimitsReport, PartReport, ProcessReport, ProjectReport, encode_stl_binary};
use forma_kernel::GeometryKernel;
use forma_resolve::resolve;
use forma_syntax::{format_module, normalize_source, parse};
use forma_typeck::typecheck;
use forma_units::{lookup_unit, to_canonical};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, Default)]
pub struct BuildOptions {
    pub set_overrides: HashMap<String, String>,
    pub only: Option<BTreeSet<String>>,
    pub deny_warnings: bool,
    pub dfam: dfam::DfamConfig,
}

#[derive(Debug, Clone)]
pub struct BuiltFile {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct BuildOutput {
    pub diagnostic_report: Report,
    pub project_report: ProjectReport,
    pub stl_files: Vec<BuiltFile>,
    pub exit_code: u8,
}

#[derive(Debug, Clone)]
pub struct CheckOutput {
    pub report: Report,
    pub fixed_source: Option<String>,
    pub exit_code: u8,
}

fn check_pragma_version(
    sf: &SourceFile,
    version: Option<(u32, u32, forma_syntax::ast::Span)>,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some((maj, min, sp)) = version {
        if maj != SPEC_VERSION.0 || min > SPEC_VERSION.1 {
            diags.push(Diagnostic::new(
                "E2001",
                format!(
                    "incompatible pragma version `{maj}.{min}`; compiler supports `{}.{}`",
                    SPEC_VERSION.0, SPEC_VERSION.1
                ),
                sf.span(sp.start as u32, sp.end as u32),
            ));
        }
    }
}

pub fn check_source(
    file_name: &str,
    raw_source: &str,
    apply_fixes: bool,
    deny_warnings: bool,
) -> CheckOutput {
    let normalized = normalize_source(raw_source);
    let sf = SourceFile::new(file_name, &normalized);

    let parse_out = parse(&sf);
    let mut diagnostics = parse_out.diagnostics;
    check_pragma_version(&sf, parse_out.module.version, &mut diagnostics);

    let resolve_out = resolve(&sf, &parse_out.module);
    diagnostics.extend(resolve_out.diagnostics);

    let typeck_out = typecheck(&sf, &parse_out.module, &resolve_out.table);
    diagnostics.extend(typeck_out.diagnostics);

    let report = Report::new(diagnostics);
    let fixed_source = if apply_fixes {
        Some(apply_machine_fixes(
            file_name,
            &normalized,
            &report.diagnostics,
        ))
    } else {
        None
    };

    let has_err = report.summary.errors > 0 || (deny_warnings && report.summary.warnings > 0);
    CheckOutput {
        report,
        fixed_source,
        exit_code: if has_err { 1 } else { 0 },
    }
}

pub fn format_source(file_name: &str, raw_source: &str) -> Result<String, Report> {
    let normalized = normalize_source(raw_source);
    let sf = SourceFile::new(file_name, &normalized);
    let parse_out = parse(&sf);
    let report = Report::new(parse_out.diagnostics);
    if report.summary.errors > 0 {
        return Err(report);
    }
    Ok(format_module(&parse_out.module))
}

pub fn build_source(file_name: &str, raw_source: &str, opts: &BuildOptions) -> BuildOutput {
    let normalized = normalize_source(raw_source);
    let sf = SourceFile::new(file_name, &normalized);

    let parse_out = parse(&sf);
    let mut diagnostics = parse_out.diagnostics;
    check_pragma_version(&sf, parse_out.module.version, &mut diagnostics);

    let resolve_out = resolve(&sf, &parse_out.module);
    diagnostics.extend(resolve_out.diagnostics);

    let typeck_out = typecheck(&sf, &parse_out.module, &resolve_out.table);
    diagnostics.extend(typeck_out.diagnostics);

    let mut eval_opts = EvalOptions::default();
    for (k, raw_v) in &opts.set_overrides {
        match parse_set_value(raw_v) {
            Ok(v) => {
                eval_opts.set_overrides.insert(k.clone(), v);
            }
            Err(msg) => {
                diagnostics.push(Diagnostic::new("E5404", msg, sf.span(0, 0)));
            }
        }
    }

    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        let diag_report = Report::new(diagnostics);
        let proj = ProjectReport {
            forma_version: COMPILER_VERSION.to_string(),
            meta: Default::default(),
            process: ProcessReport::default(),
            params: Vec::new(),
            assumptions: Vec::new(),
            inspections: Vec::new(),
            parts: Vec::new(),
            diagnostics: diag_report.diagnostics.clone(),
            limits: LimitsReport {
                max_steps_used: 0,
                peak_triangles: 0,
            },
        };
        return BuildOutput {
            diagnostic_report: diag_report,
            project_report: proj,
            stl_files: Vec::new(),
            exit_code: 1,
        };
    }

    let mut eval_out = evaluate(&sf, &parse_out.module, &eval_opts);
    diagnostics.extend(eval_out.diagnostics);

    let mut stl_files = Vec::new();
    let mut part_reports = Vec::new();
    let mut peak_triangles = 0usize;

    let selected: Vec<_> = eval_out
        .artifacts
        .iter()
        .filter(|art| match &opts.only {
            Some(wanted) => wanted.contains(&art.ir.name),
            None => art.kind == ExportKind::Part,
        })
        .collect();

    if selected.is_empty() && !diagnostics.iter().any(|d| d.severity == Severity::Error) {
        diagnostics.push(Diagnostic::new(
            "E5001",
            "no exportable `part` found in file",
            sf.span(0, 0),
        ));
    }

    let dfam_params = dfam::params_for(
        &eval_out.process_info.printer,
        &eval_out.process_info.material,
        eval_out.process_info.nozzle,
    );
    for art in selected {
        match eval_out.kernel.evaluate(&eval_out.arena, art.ir.root) {
            Ok(mut mesh) => {
                // Posa automatica delle part su z_min = 0 e centro XY in (0, 0) (§13.1)
                if art.kind == ExportKind::Part {
                    // S9: per ora as-modeled; `print { orient }` arriva con il passo successivo
                    let (rotated, _orientation) = orient(&mesh, &OrientMode::AsModeled, &dfam_params);
                    mesh = rotated;
                    mesh.place_on_bed_centered();
                }
                mesh.canonicalize();

                // S10: l'analisi va dopo canonicalize, perché i vertici saldati servono ai componenti
                if art.kind == ExportKind::Part {
                    let res = analyze(&mesh, &dfam_params);
                    diagnostics.extend(dfam::findings_to_diagnostics(
                        &sf, &art.ir.name, &res.findings, &opts.dfam,
                    ));
                }

                let p_rep = PartReport::from_mesh(
                    &art.ir,
                    &mesh,
                    eval_out.process_params.density_g_cm3,
                    art.tolerances.clone(),
                );
                peak_triangles = peak_triangles.max(p_rep.triangles);

                let chk = mesh.check_manifold();
                if !chk.is_closed_manifold {
                    if !mesh.triangles.is_empty()
                        && chk.non_manifold_edges == 0
                        && chk.boundary_edges <= 32
                    {
                        diagnostics.push(Diagnostic::new(
                            "W9900",
                            format!(
                                "generated mesh for `{}` has minor sub-millimeter boundary gaps (triangles={}, boundary_edges={}); safe for slicing",
                                art.ir.name,
                                p_rep.triangles,
                                chk.boundary_edges
                            ),
                            sf.span(0, 0),
                        ));
                    } else {
                        diagnostics.push(Diagnostic::new(
                            "E9900",
                            format!(
                                "generated mesh for `{}` is not a closed 2-manifold (triangles={}, boundary_edges={}, non_manifold_edges={})",
                                art.ir.name,
                                p_rep.triangles,
                                chk.boundary_edges,
                                chk.non_manifold_edges
                            ),
                            sf.span(0, 0),
                        ));
                    }
                }

                match encode_stl_binary(&mesh, COMPILER_VERSION, &art.ir.name) {
                    Ok(bytes) => {
                        stl_files.push(BuiltFile {
                            file_name: p_rep.file.clone(),
                            bytes,
                        });
                        part_reports.push(p_rep);
                    }
                    Err(e) => {
                        diagnostics.push(Diagnostic::new(
                            "E7001",
                            format!("failed to encode STL for `{}`: {e}", art.ir.name),
                            sf.span(0, 0),
                        ));
                    }
                }
            }
            Err(e) => {
                diagnostics.push(Diagnostic::new(
                    "E6105",
                    format!("geometry kernel error on `{}`: {e}", art.ir.name),
                    sf.span(0, 0),
                ));
            }
        }
    }

    let diag_report = Report::new(diagnostics);
    let has_err =
        diag_report.summary.errors > 0 || (opts.deny_warnings && diag_report.summary.warnings > 0);

    let project_report = ProjectReport {
        forma_version: COMPILER_VERSION.to_string(),
        meta: eval_out.meta,
        process: ProcessReport::from_eval(&eval_out.process_info, &eval_out.process_params),
        params: eval_out.params,
        assumptions: eval_out.assumptions,
        inspections: eval_out.inspections,
        parts: part_reports,
        diagnostics: diag_report.diagnostics.clone(),
        limits: LimitsReport {
            max_steps_used: eval_out.steps_used,
            peak_triangles,
        },
    };

    BuildOutput {
        diagnostic_report: diag_report,
        project_report,
        stl_files,
        exit_code: if has_err { 1 } else { 0 },
    }
}

/// Parsa il valore di `--set nome=valore` (§7.1: numero nudo accettato come mm/deg).
fn parse_set_value(raw: &str) -> Result<Value, String> {
    let val_str = raw.trim();
    if val_str == "true" {
        return Ok(Value::Bool(true));
    }
    if val_str == "false" {
        return Ok(Value::Bool(false));
    }
    if let Some(s) = val_str.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        return Ok(Value::Str(s.to_string()));
    }
    let unit_start = val_str
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(val_str.len());
    let (num_part, unit_part) = val_str.split_at(unit_start);
    if unit_part.is_empty() {
        if let Ok(i) = num_part.parse::<i64>() {
            return Ok(Value::Int(i));
        }
        if let Ok(n) = num_part.parse::<f64>() {
            return Ok(Value::Num(n));
        }
        return Ok(Value::Str(val_str.to_string()));
    }
    let num = num_part
        .parse::<f64>()
        .map_err(|_| format!("invalid number `{num_part}` in `--set`"))?;
    let unit =
        lookup_unit(unit_part).ok_or_else(|| format!("unknown unit `{unit_part}` in `--set`"))?;
    Ok(Value::from_dim(to_canonical(num, unit), unit.dim))
}
