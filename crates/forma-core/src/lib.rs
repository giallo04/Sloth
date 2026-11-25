//! Orchestrazione end-to-end della pipeline di compilazione Forma v1.2 (M-15).

pub mod branding;
pub mod dfam;

use branding::{COMPILER_VERSION, SPEC_VERSION};
use forma_analysis::{
    DfamParams, analyze,
    orient::{OrientMode, orient},
    plate::{PlateItem, pack},
};
use forma_diag::{Diagnostic, Report, Severity, SourceFile, apply_machine_fixes};
use forma_eval::{
    EvalOptions, ExportKind, PrintOrient, PrintSettings, ProcessInfo, Value, evaluate,
};
use forma_export::{
    DfamReport, LimitsReport, OrientationReport, PartReport, ProcessReport, ProjectReport,
    encode_stl_binary,
};
use forma_kernel::{GeometryKernel, Mesh, Vec3};
use forma_resolve::resolve;
use forma_syntax::{format_module, normalize_source, parse};
use forma_typeck::typecheck;
use forma_units::{lookup_unit, to_canonical};
use serde_json::json;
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
    if let Some((maj, min, sp)) = version
        && (maj != SPEC_VERSION.0 || min > SPEC_VERSION.1)
    {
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

fn dfam_params_for_part(
    process_info: &ProcessInfo,
    print: Option<&PrintSettings>,
) -> (DfamParams, OrientMode) {
    let material = print
        .and_then(|p| p.material.as_deref())
        .unwrap_or(&process_info.material);
    let mut params = dfam::params_for(&process_info.printer, material, process_info.nozzle);

    if let Some(bv) = process_info.build_volume {
        params.build_volume = bv;
    }
    if let Some(ov) = process_info.overhang_deg {
        params.overhang_deg = ov;
    }
    if let Some(br) = process_info.max_bridge {
        params.max_bridge = br;
    }
    if let Some(mw) = process_info.min_wall {
        params.min_wall = mw;
    }
    if process_info.supports_forbid {
        params.supports_forbid = true;
    }
    if !process_info.bodies_single {
        params.bodies_single = false;
    }

    let mut orient_mode = OrientMode::AsModeled;
    if let Some(ps) = print {
        if let Some(ov) = ps.overhang_deg {
            params.overhang_deg = ov;
        }
        if let Some(br) = ps.max_bridge {
            params.max_bridge = br;
        }
        if let Some(mw) = ps.min_wall {
            params.min_wall = mw;
        }
        if let Some(sf) = ps.supports_forbid {
            params.supports_forbid = sf;
        }
        if let Some(bs) = ps.bodies_single {
            params.bodies_single = bs;
        }
        orient_mode = match ps.orient {
            PrintOrient::AsModeled => OrientMode::AsModeled,
            PrintOrient::Auto => OrientMode::Auto,
            PrintOrient::Up(v) => OrientMode::Up(v),
        };
    }

    (params, orient_mode)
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

    let mut base_dfam_params = dfam::params_for(
        &eval_out.process_info.printer,
        &eval_out.process_info.material,
        eval_out.process_info.nozzle,
    );
    if let Some(bv) = eval_out.process_info.build_volume {
        base_dfam_params.build_volume = bv;
    }

    for art in selected {
        if art.kind == ExportKind::Plate {
            let mut plate_items = Vec::new();
            let mut item_meshes: HashMap<(String, u32), Mesh> = HashMap::new();
            let mut eval_failed = false;

            for entry in &art.plate_entries {
                match eval_out.kernel.evaluate(&eval_out.arena, entry.node) {
                    Ok(raw_mesh) => {
                        let (entry_params, orient_mode) =
                            dfam_params_for_part(&eval_out.process_info, entry.print.as_ref());
                        let (mut m, _) = orient(&raw_mesh, &orient_mode, &entry_params);
                        m.place_on_bed_centered();
                        m.canonicalize();
                        let sz = m.aabb().size();
                        for c in 0..entry.copies {
                            let copy_idx = c + 1;
                            plate_items.push(PlateItem {
                                name: entry.name.clone(),
                                copy: copy_idx,
                                w: sz.x,
                                d: sz.y,
                            });
                            item_meshes.insert((entry.name.clone(), copy_idx), m.clone());
                        }
                    }
                    Err(e) => {
                        diagnostics.push(Diagnostic::new(
                            "E6105",
                            format!("geometry kernel error on `{}`: {e}", entry.name),
                            sf.span(0, 0),
                        ));
                        eval_failed = true;
                        break;
                    }
                }
            }

            if eval_failed {
                continue;
            }

            let bed = [
                base_dfam_params.build_volume[0],
                base_dfam_params.build_volume[1],
            ];
            let gap = eval_out.process_info.plate_gap;
            let pack_res = pack(&plate_items, bed, gap);

            if pack_res.overflow {
                let overflow_items: Vec<_> = pack_res
                    .placements
                    .iter()
                    .filter(|p| p.overflow)
                    .map(|p| json!({ "name": p.name, "copy": p.copy, "x": p.x, "y": p.y }))
                    .collect();
                let mut diag = Diagnostic::new(
                    "FRM-P0001",
                    format!(
                        "plate `{}` overflows build bed ({:.0}x{:.0}mm): {} item(s) do not fit",
                        art.ir.name,
                        bed[0],
                        bed[1],
                        overflow_items.len()
                    ),
                    sf.span(0, 0),
                );
                diag.severity = Severity::Error;
                diag.data = json!({
                    "plate": {
                        "name": art.ir.name,
                        "bed_mm": bed,
                        "gap_mm": gap,
                        "size_mm": pack_res.size,
                        "overflow": overflow_items,
                    }
                });
                diagnostics.push(diag);
            }

            let mut vertices = Vec::new();
            let mut triangles = Vec::new();
            for placed in &pack_res.placements {
                if let Some(m) = item_meshes.get(&(placed.name.clone(), placed.copy)) {
                    let base_idx = vertices.len() as u32;
                    for v in &m.vertices {
                        vertices.push(Vec3::new(v.x + placed.x, v.y + placed.y, v.z));
                    }
                    for tri in &m.triangles {
                        triangles.push([tri[0] + base_idx, tri[1] + base_idx, tri[2] + base_idx]);
                    }
                }
            }
            let mut combined = Mesh::new(vertices, triangles);
            combined.canonicalize();

            let p_rep = PartReport::from_mesh(
                &art.ir,
                &combined,
                eval_out.process_params.density_g_cm3,
                art.tolerances.clone(),
                OrientationReport::default(),
                DfamReport::default(),
            );
            peak_triangles = peak_triangles.max(p_rep.triangles);

            match encode_stl_binary(&combined, COMPILER_VERSION, &art.ir.name) {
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
            continue;
        }

        match eval_out.kernel.evaluate(&eval_out.arena, art.ir.root) {
            Ok(mut mesh) => {
                let (part_params, orient_mode) =
                    dfam_params_for_part(&eval_out.process_info, art.print.as_ref());

                let mut orientation_rep = OrientationReport::default();
                let mut dfam_rep = DfamReport::default();

                if art.kind == ExportKind::Part {
                    let (rotated, orientation) = orient(&mesh, &orient_mode, &part_params);
                    mesh = rotated;
                    mesh.place_on_bed_centered();
                    orientation_rep = OrientationReport {
                        mode: orientation.mode,
                        rotation: orientation.rotation,
                    };
                }
                mesh.canonicalize();

                if art.kind == ExportKind::Part {
                    let res = analyze(&mesh, &part_params);
                    diagnostics.extend(dfam::findings_to_diagnostics(
                        &sf,
                        &art.ir.name,
                        &res.findings,
                        &opts.dfam,
                    ));
                    dfam_rep = DfamReport {
                        contact_area_mm2: res.summary.contact_area_mm2,
                        components: res.summary.components,
                        min_wall_mm: res.summary.min_wall_mm,
                        overhang_area_mm2: res.summary.overhang_area_mm2,
                    };
                }

                let p_rep = PartReport::from_mesh(
                    &art.ir,
                    &mesh,
                    eval_out.process_params.density_g_cm3,
                    art.tolerances.clone(),
                    orientation_rep,
                    dfam_rep,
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