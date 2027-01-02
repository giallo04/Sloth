// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Orchestrazione end-to-end della pipeline di compilazione Sloth v1.2 (M-15 / M-20).

pub mod branding;
pub mod dfam;
pub mod gate;
pub mod grammar;
pub mod idioms;
pub mod imports;
pub mod inspect;
pub mod kernel;
pub mod limits;
mod lints;
pub mod migrate;
mod migrate_sugar;

use branding::{COMPILER_VERSION, SPEC_VERSION};
pub use gate::{DefectKind, GateDecision, GateReport};
pub use kernel::{KernelChoice, default_kernel_name};
use kernel::{kernel_factory, note_kernel};
use rayon::prelude::*;
use serde_json::json;
use sloth_analysis::{
    DfamParams, analyze,
    orient::{OrientMode, orient},
    plate::{PlateItem, pack},
};
use sloth_diag::{Diagnostic, Report, Severity, SourceFile, apply_machine_fixes};
use sloth_eval::{
    ArtifactTarget, EvalOptions, ExportKind, GlobalEvalState, PrintOrient, PrintSettings,
    ProcessInfo, Value, evaluate_artifact, evaluate_globals,
};
use sloth_export::{
    DfamReport, ExportPart, ExportPlacement, LimitsReport, OrientationReport, PartReport,
    ProcessReport, ProjectReport, encode_3mf, encode_3mf_multi, encode_glb, encode_obj, encode_ply,
    encode_stl_binary,
};
use sloth_kernel::{Mesh, Vec3};
use sloth_lower::{sugar, units};
use sloth_resolve::resolve;
use sloth_syntax::ast::{ItemKind, Module, TypeKind};
use sloth_syntax::{format_module, normalize_source, parse};
use sloth_typeck::typecheck;
use sloth_units::{lookup_unit, to_canonical};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, Default)]
pub struct BuildOptions {
    /// Solo stima (M-62): valuta le parti senza fare il meshing.
    pub dry_run: bool,
    pub set_overrides: HashMap<String, String>,
    pub only: Option<BTreeSet<String>>,
    pub deny_warnings: bool,
    pub dfam: dfam::DfamConfig,
    pub limits: limits::LimitsConfig,
    pub jobs: Option<usize>,
    pub kernel: KernelChoice,
    /// Esporta anche una mesh difettosa (al posto di un errore esce `SLO-W9900`): uso ispezione, non stampa. Mai con mesh vuota.
    pub allow_open_mesh: bool,
    /// Scrive anche `<parte>.3mf` (con il colore per triangolo, M-41).
    pub export_3mf: bool,
    /// Scrive anche <parte>.obj e, se c'e' colore, <parte>.mtl (M-41c).
    pub export_obj: bool,
    /// Scrive anche <parte>.ply (colore per faccia, M-41c).
    pub export_ply: bool,
    /// Scrive anche `<parte>.glb` (glTF binario, un materiale PBR per colore, M-41).
    pub export_glb: bool,
    /// Anteprima PNG (griglia 2x2 di viste), file `<Parte>.png`.
    pub export_png: bool,
    /// Parametri dell'anteprima PNG (viste, sezione, zoom, turntable, cella). `None` = default.
    pub preview: Option<sloth_export::preview::PreviewRequest>,
}

#[derive(Debug, Clone)]
pub struct BuiltFile {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct BuildOutput {
    /// Stime per parte (solo con `dry_run`).
    pub estimates: Vec<estimate::PartEstimate>,
    pub diagnostic_report: Report,
    pub project_report: ProjectReport,
    pub stl_files: Vec<BuiltFile>,
    /// File aggiuntivi richiesti con `--export` (3MF, ...).
    pub extra_files: Vec<BuiltFile>,
    pub exit_code: u8,
    /// Tempi per fase (solo per `--stats`).
    pub stats: BuildStats,
    /// Tempo e triangoli per singola parte/piatto (solo per `--stats`), nell'ordine di build.
    pub part_stats: Vec<PartStat>,
}

/// Tempo di costruzione di un singolo target (`--stats`). Non finisce mai nei file prodotti.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartStat {
    /// Nome del file di output del target (es. `Base.stl`), o il nome del target se fallito.
    pub name: String,
    /// Tempo di meshing e analisi di questo target (ms, tempo reale del worker).
    pub ms: f64,
    /// Triangoli prodotti.
    pub triangles: usize,
}

/// Tempi per fase di una build. Solo per `--stats`: non finiscono mai nei file prodotti.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildStats {
    /// Parsing, risoluzione dei nomi e controllo dei tipi.
    pub front_ms: f64,
    /// Valutazione degli elementi di primo livello.
    pub globals_ms: f64,
    /// Costruzione dei target (tempo reale, anche se in parallelo).
    pub parts_ms: f64,
    /// Tempo totale di `build_source`.
    pub total_ms: f64,
}

#[derive(Debug, Clone)]
pub struct CheckOutput {
    pub report: Report,
    pub fixed_source: Option<String>,
    pub exit_code: u8,
}

fn check_pragma_version(
    sf: &SourceFile,
    version: Option<(u32, u32, sloth_syntax::ast::Span)>,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some((maj, min, sp)) = version
        && (maj, min) != (2, 0)
        && (maj != SPEC_VERSION.0 || min > SPEC_VERSION.1)
    {
        diags.push(Diagnostic::new(
            "E2001",
            format!(
                "incompatible pragma version `{maj}.{min}`; compiler supports `{}.{}`",
                SPEC_VERSION.0, SPEC_VERSION.1
            ),
            sf.span(sp.start as u32, sp.end as u32),
        )
        .with_help("accepted versions are `1.0`, `1.1`, `1.2` (same semantics) and `2.0` (implicit units); write `sloth 1.2;` as the first statement"));
    }
}

/// `.at`, `.color` e `#colore` dei file `sloth 2.0;` (RFC A2 e A3).
fn apply_sugar(
    sf: &SourceFile,
    expansion: &imports::Expansion,
    module: &mut sloth_syntax::ast::Module,
    diags: &mut Vec<Diagnostic>,
) {
    let (dialects, _) = expansion.dialects(module);
    diags.extend(sugar::apply(sf, module, &|off| dialects(off).implicit));
}

/// Unità implicite dei file `sloth 2.0;` (RFC A1): il resto della pipeline vede quantità.
fn apply_dialect(
    sf: &SourceFile,
    expansion: &imports::Expansion,
    module: &mut sloth_syntax::ast::Module,
    diags: &mut Vec<Diagnostic>,
) {
    let (dialects, any) = expansion.dialects(module);
    if !any {
        return;
    }
    let inferred = units::infer(sf, module, &dialects, &|off| expansion.line_of(off));
    units::apply(module, &inferred);
    diags.extend(inferred.diagnostics);
}

/// In `sloth 2.0;` un `--set` senza unità vale nell'unità implicita del file del `param`.
fn with_implicit_unit(
    v: Value,
    name: &str,
    expansion: &imports::Expansion,
    module: &Module,
) -> Value {
    let n = match v {
        Value::Int(i) => i as f64,
        Value::Num(n) => n,
        _ => return v,
    };
    let Some((ty, at)) = module.items.iter().find_map(|it| match &it.kind {
        ItemKind::Param { name: p, ty, .. } if p.name == name => Some((ty, it.span.start)),
        _ => None,
    }) else {
        return v;
    };
    let fd = expansion.dialects(module).0(at);
    let unit = match &ty.kind {
        TypeKind::Named(t) if t == "Length" => fd.length,
        TypeKind::Named(t) if t == "Angle" => "deg",
        _ => return v,
    };
    match lookup_unit(unit) {
        Some(u) if fd.implicit => Value::from_dim(to_canonical(n, u), u.dim),
        _ => v,
    }
}

/// Risultato del front end condiviso da `check_source` e `build_source` (D-57).
struct Frontend {
    expansion: imports::Expansion,
    sf: SourceFile,
    module: Module,
    diagnostics: Vec<Diagnostic>,
}

/// Unica sequenza del front end: import, parsing, versione, riscritture di `sloth 2.0;`
/// (forme brevi, poi unità implicite: l'ordine è un vincolo, vedi `sloth_lower::PASSES`),
/// risoluzione e type checking. Con errori di import non si va oltre e si restituiscono
/// solo quelli.
fn frontend(
    file_name: &str,
    normalized: &str,
    provider: Option<imports::SourceProvider<'_>>,
    project_root: Option<&std::path::Path>,
) -> Result<Frontend, Vec<Diagnostic>> {
    let expansion = imports::expand_with_provider(file_name, normalized, provider, project_root);
    if expansion.has_errors() {
        return Err(expansion.diagnostics.clone());
    }
    let sf = SourceFile::new(file_name, &expansion.text);

    let mut parse_out = parse(&sf);
    let mut diagnostics = parse_out.diagnostics;
    check_pragma_version(&sf, parse_out.module.version, &mut diagnostics);
    apply_sugar(&sf, &expansion, &mut parse_out.module, &mut diagnostics);
    apply_dialect(&sf, &expansion, &mut parse_out.module, &mut diagnostics);

    let resolve_out = resolve(&sf, &parse_out.module);
    diagnostics.extend(resolve_out.diagnostics);

    let typeck_out = typecheck(&sf, &parse_out.module, &resolve_out.table);
    diagnostics.extend(typeck_out.diagnostics);

    Ok(Frontend {
        expansion,
        sf,
        module: parse_out.module,
        diagnostics,
    })
}

pub fn check_source(
    file_name: &str,
    raw_source: &str,
    apply_fixes: bool,
    deny_warnings: bool,
) -> CheckOutput {
    check_source_with_provider(
        file_name,
        raw_source,
        apply_fixes,
        deny_warnings,
        None,
        None,
    )
}

/// Come [`check_source`], ma legge eventuali file importati con `use` da `provider` e/o
/// impedisce accessi fuori da `project_root`.
pub fn check_source_with_provider(
    file_name: &str,
    raw_source: &str,
    apply_fixes: bool,
    deny_warnings: bool,
    provider: Option<imports::SourceProvider<'_>>,
    project_root: Option<&std::path::Path>,
) -> CheckOutput {
    let normalized = normalize_source(raw_source);
    let Frontend {
        expansion,
        sf,
        mut diagnostics,
        ..
    } = match frontend(file_name, &normalized, provider, project_root) {
        Ok(f) => f,
        Err(diagnostics) => {
            return CheckOutput {
                report: Report::new(diagnostics),
                fixed_source: None,
                exit_code: 1,
            };
        }
    };

    if !diagnostics.iter().any(|d| d.severity == Severity::Error) {
        diagnostics.extend(lints::run(&sf));
    }
    let report = Report::new(expansion.remap(diagnostics));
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

/// `(parte, ir_hash)` di ogni bersaglio, senza meshing finale: serve a `fmt --migrate`.
pub fn ir_hashes(file_name: &str, raw_source: &str) -> Result<Vec<(String, String)>, Report> {
    let normalized = normalize_source(raw_source);
    let Frontend {
        expansion,
        sf,
        module,
        mut diagnostics,
    } = frontend(file_name, &normalized, None, None).map_err(Report::new)?;
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return Err(Report::new(expansion.remap(diagnostics)));
    }
    let opts = BuildOptions::default();
    let mut eval_opts = EvalOptions {
        base_dir: Some(match std::path::Path::new(file_name).parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => std::path::PathBuf::from("."),
        }),
        ..Default::default()
    };
    opts.limits.apply_to_eval(&mut eval_opts);
    if let Ok(kernel) = kernel_factory(opts.kernel) {
        eval_opts.kernel = kernel;
    }
    let global = evaluate_globals(&sf, &module, &eval_opts);
    diagnostics.extend(global.diagnostics.iter().cloned());
    let mut out = Vec::new();
    for target in &global.targets {
        let mut single = evaluate_artifact(&sf, &module, &global, target, &eval_opts);
        diagnostics.extend(std::mem::take(&mut single.diagnostics));
        if let Some(art) = single.artifact {
            out.push((target.name.clone(), art.ir.root_hash.to_hex()));
        }
    }
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return Err(Report::new(expansion.remap(diagnostics)));
    }
    Ok(out)
}

/// `sloth check --expand`: il sorgente dopo le riscritture di `sloth 2.0;` (forma lunga).
pub fn expand_source(file_name: &str, raw_source: &str) -> Result<String, Report> {
    let normalized = normalize_source(raw_source);
    let f = frontend(file_name, &normalized, None, None).map_err(Report::new)?;
    let report = Report::new(f.expansion.remap(f.diagnostics));
    if report.summary.errors > 0 {
        return Err(report);
    }
    Ok(format_module(&f.module))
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
    if let Some(mc) = process_info.max_colors {
        params.max_colors = Some(mc);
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
        if let Some(mc) = ps.max_colors {
            params.max_colors = Some(mc);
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

struct ItemBuildResult {
    stl: Option<BuiltFile>,
    extra: Vec<BuiltFile>,
    report: Option<PartReport>,
    inspections: Vec<sloth_eval::InspectionRecord>,
    diagnostics: Vec<Diagnostic>,
    steps_used: usize,
    triangles: usize,
}

/// `build_single_target` con il tempo impiegato (ms).
fn build_single_target_timed(
    sf: &SourceFile,
    module: &sloth_syntax::ast::Module,
    global_state: &GlobalEvalState,
    target: &ArtifactTarget,
    eval_opts: &EvalOptions,
    opts: &BuildOptions,
) -> (ItemBuildResult, f64) {
    let t0 = std::time::Instant::now();
    let r = build_single_target(sf, module, global_state, target, eval_opts, opts);
    (r, t0.elapsed().as_secs_f64() * 1000.0)
}

fn build_single_target(
    sf: &SourceFile,
    module: &sloth_syntax::ast::Module,
    global_state: &GlobalEvalState,
    target: &ArtifactTarget,
    eval_opts: &EvalOptions,
    opts: &BuildOptions,
) -> ItemBuildResult {
    let mut single = evaluate_artifact(sf, module, global_state, target, eval_opts);
    let mut local_diags = std::mem::take(&mut single.diagnostics);

    let Some(art) = single.artifact else {
        return ItemBuildResult {
            stl: None,
            extra: Vec::new(),
            report: None,
            inspections: single.inspections,
            diagnostics: local_diags,
            steps_used: single.steps_used,
            triangles: 0,
        };
    };

    let mut base_dfam_params = dfam::params_for(
        &global_state.process_info.printer,
        &global_state.process_info.material,
        global_state.process_info.nozzle,
    );
    if let Some(bv) = global_state.process_info.build_volume {
        base_dfam_params.build_volume = bv;
    }

    if art.kind == ExportKind::Plate {
        let mut plate_items = Vec::new();
        let mut item_meshes: HashMap<(String, u32), Mesh> = HashMap::new();

        for entry in &art.plate_entries {
            match single.kernel.evaluate(&single.arena, entry.node) {
                Ok(raw_mesh) => {
                    let (entry_params, orient_mode) =
                        dfam_params_for_part(&global_state.process_info, entry.print.as_ref());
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
                    local_diags.push(Diagnostic::new(
                        "E6105",
                        format!("geometry kernel error on `{}`: {e}", entry.name),
                        sf.span(0, 0),
                    ));
                    return ItemBuildResult {
                        stl: None,
                        extra: Vec::new(),
                        report: None,
                        inspections: single.inspections,
                        diagnostics: local_diags,
                        steps_used: single.steps_used,
                        triangles: 0,
                    };
                }
            }
        }

        note_kernel(sf, &art.ir.name, &*single.kernel, &mut local_diags);
        let bed = [
            base_dfam_params.build_volume[0],
            base_dfam_params.build_volume[1],
        ];
        let gap = global_state.process_info.plate_gap;
        let pack_res = pack(&plate_items, bed, gap);

        if pack_res.overflow {
            let overflow_items: Vec<_> = pack_res
                .placements
                .iter()
                .filter(|p| p.overflow)
                .map(|p| json!({ "name": p.name, "copy": p.copy, "x": p.x, "y": p.y }))
                .collect();
            let mut diag = Diagnostic::new(
                "SLO-P0001",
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
            local_diags.push(diag);
        }

        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        let mut plate_regions: Vec<u32> = Vec::new();
        for placed in &pack_res.placements {
            if let Some(m) = item_meshes.get(&(placed.name.clone(), placed.copy)) {
                let base_idx = vertices.len() as u32;
                for i in 0..m.triangles.len() {
                    plate_regions.push(m.region_of(i));
                }
                for v in &m.vertices {
                    vertices.push(Vec3::new(v.x + placed.x, v.y + placed.y, v.z));
                }
                for tri in &m.triangles {
                    triangles.push([tri[0] + base_idx, tri[1] + base_idx, tri[2] + base_idx]);
                }
            }
        }
        let mut combined = Mesh::new(vertices, triangles);
        let plate_has_color = plate_regions.iter().any(|r| *r != 0);
        if plate_has_color && plate_regions.len() == combined.triangles.len() {
            combined.regions = plate_regions;
        }
        combined.canonicalize();

        if combined.triangles.len() > opts.limits.max_triangles {
            local_diags.push(Diagnostic::new(
                "E9003",
                format!(
                    "plate `{}` exceeds triangle limit ({} > {})",
                    art.ir.name,
                    combined.triangles.len(),
                    opts.limits.max_triangles
                ),
                sf.span(0, 0),
            ));
            return ItemBuildResult {
                stl: None,
                extra: Vec::new(),
                report: None,
                inspections: single.inspections,
                diagnostics: local_diags,
                steps_used: single.steps_used,
                triangles: combined.triangles.len(),
            };
        }

        let p_rep = PartReport::from_mesh(
            &art.ir,
            &combined,
            global_state.process_params.density_g_cm3,
            art.tolerances.clone(),
            OrientationReport::default(),
            DfamReport::default(),
        );
        let tri_count = p_rep.triangles;

        let mut extra: Vec<BuiltFile> = Vec::new();
        if opts.export_3mf {
            // M-41: un solo 3MF per il piatto, un <object>/<item> per ogni copia, con la
            // posizione calcolata dal packer (le mesh restano non traslate).
            let mut names: Vec<String> = Vec::new();
            let mut meshes: Vec<&Mesh> = Vec::new();
            let mut places: Vec<ExportPlacement> = Vec::new();
            for placed in &pack_res.placements {
                if let Some(m) = item_meshes.get(&(placed.name.clone(), placed.copy)) {
                    names.push(format!("{}_{}", placed.name, placed.copy));
                    meshes.push(m);
                    places.push(ExportPlacement {
                        translate: [placed.x, placed.y, 0.0],
                        rot_z_deg: 0.0,
                    });
                }
            }
            let parts: Vec<ExportPart<'_>> = names
                .iter()
                .zip(&meshes)
                .map(|(n, m)| ExportPart {
                    name: n.as_str(),
                    mesh: m,
                    material: None,
                })
                .collect();
            extra.push(BuiltFile {
                file_name: format!("{}.3mf", art.ir.name),
                bytes: encode_3mf_multi(&parts, Some(&places)),
            });
        }
        if opts.export_png {
            let verts: Vec<[f64; 3]> = combined.vertices.iter().map(|v| [v.x, v.y, v.z]).collect();
            let req = opts.preview.clone().unwrap_or_default();
            for (suffix, bytes) in sloth_export::preview::render_request(
                &verts,
                &combined.triangles,
                &combined.regions,
                &req,
            ) {
                extra.push(BuiltFile {
                    file_name: format!("{}{suffix}.png", art.ir.name),
                    bytes,
                });
            }
        }
        if opts.export_glb {
            extra.push(BuiltFile {
                file_name: format!("{}.glb", art.ir.name),
                bytes: encode_glb(&[ExportPart {
                    name: &art.ir.name,
                    mesh: &combined,
                    material: None,
                }]),
            });
        }
        return match encode_stl_binary(&combined, COMPILER_VERSION, &art.ir.name) {
            Ok(bytes) => ItemBuildResult {
                extra,
                stl: Some(BuiltFile {
                    file_name: p_rep.file.clone(),
                    bytes,
                }),
                report: Some(p_rep),
                inspections: single.inspections,
                diagnostics: local_diags,
                steps_used: single.steps_used,
                triangles: tri_count,
            },
            Err(e) => {
                local_diags.push(Diagnostic::new(
                    "E7001",
                    format!("failed to encode STL for `{}`: {e}", art.ir.name),
                    sf.span(0, 0),
                ));
                ItemBuildResult {
                    stl: None,
                    extra: Vec::new(),
                    report: None,
                    inspections: single.inspections,
                    diagnostics: local_diags,
                    steps_used: single.steps_used,
                    triangles: tri_count,
                }
            }
        };
    }

    match single.kernel.evaluate_owned(&single.arena, art.ir.root) {
        Ok(mut mesh) => {
            note_kernel(sf, &art.ir.name, &*single.kernel, &mut local_diags);
            if mesh.triangles.len() > opts.limits.max_triangles {
                local_diags.push(Diagnostic::new(
                    "E9003",
                    format!(
                        "artifact `{}` exceeds triangle limit ({} > {})",
                        art.ir.name,
                        mesh.triangles.len(),
                        opts.limits.max_triangles
                    ),
                    sf.span(0, 0),
                ));
                return ItemBuildResult {
                    stl: None,
                    extra: Vec::new(),
                    report: None,
                    inspections: single.inspections,
                    diagnostics: local_diags,
                    steps_used: single.steps_used,
                    triangles: mesh.triangles.len(),
                };
            }

            let (mut part_params, orient_mode) =
                dfam_params_for_part(&global_state.process_info, art.print.as_ref());
            if part_params.max_colors.is_none() {
                part_params.max_colors = opts.dfam.max_colors();
            }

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
                local_diags.extend(dfam::findings_to_diagnostics(
                    sf,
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
                global_state.process_params.density_g_cm3,
                art.tolerances.clone(),
                orientation_rep,
                dfam_rep,
            );
            let tri_count = p_rep.triangles;

            // Cancello di chiusura sulla mesh finale esportata (M1, BR-06).
            let gate_rep = gate::check_mesh(&mesh);
            let decision = gate::decide(&gate_rep, opts.allow_open_mesh);
            let mut p_rep = p_rep;
            p_rep.is_closed_manifold = gate_rep.is_closed_manifold();
            p_rep.defects = sloth_export::report::DefectCounts {
                free_edges: gate_rep.closure.free_edges,
                non_manifold_edges: gate_rep.closure.non_manifold_edges,
                self_intersections: gate_rep.closure.self_intersections,
                degenerate_triangles: gate_rep.closure.degenerate_triangles,
                orientation: gate_rep.closure.incoherent_edges
                    + usize::from(gate_rep.closure.inverted),
            };
            p_rep.exported_defective = decision == GateDecision::ExportDefective;
            for (code, message, data) in gate::diagnostics(&art.ir.name, &gate_rep, decision) {
                let mut d = Diagnostic::new(code, message, sf.span(0, 0));
                d.data = data;
                local_diags.push(d);
            }

            let has_color = mesh.regions.iter().any(|&r| r != 0);
            let mut extra: Vec<BuiltFile> = Vec::new();
            if opts.export_3mf {
                extra.push(BuiltFile {
                    file_name: format!("{}.3mf", art.ir.name),
                    bytes: encode_3mf(&mesh, &art.ir.name),
                });
            }
            if opts.export_obj {
                let mtl_name = format!("{}.mtl", art.ir.name);
                let files = encode_obj(&mesh, &art.ir.name, &mtl_name);
                extra.push(BuiltFile {
                    file_name: format!("{}.obj", art.ir.name),
                    bytes: files.obj,
                });
                if let Some(mtl) = files.mtl {
                    extra.push(BuiltFile {
                        file_name: mtl_name,
                        bytes: mtl,
                    });
                }
            }
            if opts.export_png {
                let verts: Vec<[f64; 3]> = mesh.vertices.iter().map(|v| [v.x, v.y, v.z]).collect();
                let req = opts.preview.clone().unwrap_or_default();
                for (suffix, bytes) in sloth_export::preview::render_request(
                    &verts,
                    &mesh.triangles,
                    &mesh.regions,
                    &req,
                ) {
                    extra.push(BuiltFile {
                        file_name: format!("{}{suffix}.png", art.ir.name),
                        bytes,
                    });
                }
            }
            if opts.export_glb {
                extra.push(BuiltFile {
                    file_name: format!("{}.glb", art.ir.name),
                    bytes: encode_glb(&[ExportPart {
                        name: &art.ir.name,
                        mesh: &mesh,
                        material: None,
                    }]),
                });
            }
            if opts.export_ply {
                extra.push(BuiltFile {
                    file_name: format!("{}.ply", art.ir.name),
                    bytes: encode_ply(&mesh, &art.ir.name),
                });
            }
            if has_color
                && !(opts.export_3mf || opts.export_obj || opts.export_ply || opts.export_glb)
            {
                local_diags.push(Diagnostic::new(
                    "W5344",
                    format!(
                        "`{}` has colors but STL cannot store them; the colors are not exported (use `--export 3mf`)",
                        art.ir.name
                    ),
                    sf.span(0, 0),
                ));
            }
            let extra_names: Vec<String> = extra.iter().map(|f| f.file_name.clone()).collect();
            match encode_stl_binary(&mesh, COMPILER_VERSION, &art.ir.name) {
                Ok(bytes) => ItemBuildResult {
                    extra,
                    stl: Some(BuiltFile {
                        file_name: p_rep.file.clone(),
                        bytes,
                    }),
                    report: Some(PartReport {
                        extra_files: extra_names,
                        ..p_rep
                    }),
                    inspections: single.inspections,
                    diagnostics: local_diags,
                    steps_used: single.steps_used,
                    triangles: tri_count,
                },
                Err(e) => {
                    local_diags.push(Diagnostic::new(
                        "E7001",
                        format!("failed to encode STL for `{}`: {e}", art.ir.name),
                        sf.span(0, 0),
                    ));
                    ItemBuildResult {
                        stl: None,
                        extra: Vec::new(),
                        report: None,
                        inspections: single.inspections,
                        diagnostics: local_diags,
                        steps_used: single.steps_used,
                        triangles: tri_count,
                    }
                }
            }
        }
        Err(e) => {
            local_diags.push(Diagnostic::new(
                "E6105",
                format!("geometry kernel error on `{}`: {e}", art.ir.name),
                sf.span(0, 0),
            ));
            ItemBuildResult {
                stl: None,
                extra: Vec::new(),
                report: None,
                inspections: single.inspections,
                diagnostics: local_diags,
                steps_used: single.steps_used,
                triangles: 0,
            }
        }
    }
}

pub fn build_source(file_name: &str, raw_source: &str, opts: &BuildOptions) -> BuildOutput {
    build_source_with_provider(file_name, raw_source, opts, None, None)
}

/// Come [`build_source`], ma legge eventuali file importati con `use` da `provider` e/o
/// impedisce accessi fuori da `project_root`.
pub fn build_source_with_provider(
    file_name: &str,
    raw_source: &str,
    opts: &BuildOptions,
    provider: Option<imports::SourceProvider<'_>>,
    project_root: Option<&std::path::Path>,
) -> BuildOutput {
    let t_start = std::time::Instant::now();
    let normalized = normalize_source(raw_source);
    let Frontend {
        expansion,
        sf,
        module,
        mut diagnostics,
    } = match frontend(file_name, &normalized, provider, project_root) {
        Ok(f) => f,
        Err(diagnostics) => return import_error_output(diagnostics),
    };

    let t_front = std::time::Instant::now();
    let mut eval_opts = EvalOptions {
        base_dir: Some(match std::path::Path::new(file_name).parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => std::path::PathBuf::from("."),
        }),
        ..Default::default()
    };
    opts.limits.apply_to_eval(&mut eval_opts);
    if opts.dry_run {
        eval_opts.max_cells = usize::MAX;
    }
    match kernel_factory(opts.kernel) {
        Ok(f) => eval_opts.kernel = f,
        Err(msg) => diagnostics.push(Diagnostic::new("E6106", msg, sf.span(0, 0))),
    }
    for (k, raw_v) in &opts.set_overrides {
        match parse_set_value(raw_v) {
            Ok(v) => {
                let v = with_implicit_unit(v, k, &expansion, &module);
                eval_opts.set_overrides.insert(k.clone(), v);
            }
            Err(msg) => {
                diagnostics.push(Diagnostic::new("E5404", msg, sf.span(0, 0)));
            }
        }
    }

    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        let diag_report = Report::new(expansion.remap(diagnostics));
        let proj = ProjectReport {
            sloth_version: COMPILER_VERSION.to_string(),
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
            extra_files: Vec::new(),
            exit_code: 1,
            stats: BuildStats::default(),
            estimates: Vec::new(),
            part_stats: Vec::new(),
        };
    }

    let global_state = evaluate_globals(&sf, &module, &eval_opts);
    let t_globals = std::time::Instant::now();
    diagnostics.extend(global_state.diagnostics.iter().cloned());

    let has_plate = global_state
        .targets
        .iter()
        .any(|t| t.kind == ExportKind::Plate);
    let selected: Vec<ArtifactTarget> = global_state
        .targets
        .iter()
        .filter(|t| match &opts.only {
            Some(wanted) => wanted.contains(&t.name),
            None if has_plate => t.kind == ExportKind::Plate,
            None => t.kind == ExportKind::Part,
        })
        .cloned()
        .collect();

    if selected.is_empty() && !diagnostics.iter().any(|d| d.severity == Severity::Error) {
        diagnostics.push(Diagnostic::new(
            "E5001",
            "no exportable `part` found in file",
            sf.span(0, 0),
        ));
    }

    if opts.dry_run {
        let real_max = opts.limits.max_cells;
        let mut estimates = Vec::new();
        for t in &selected {
            let mut single = evaluate_artifact(&sf, &module, &global_state, t, &eval_opts);
            diagnostics.extend(std::mem::take(&mut single.diagnostics));
            estimates.push(estimate::PartEstimate {
                name: t.name.clone(),
                fields: estimate::estimate_fields(&single.arena, real_max),
            });
        }
        let diag_report = Report::new(expansion.remap(diagnostics));
        let exit_code = if diag_report.summary.errors > 0 { 1 } else { 0 };
        let project_report = ProjectReport {
            sloth_version: COMPILER_VERSION.to_string(),
            meta: global_state.meta,
            process: ProcessReport::from_eval(
                &global_state.process_info,
                &global_state.process_params,
            ),
            params: global_state.params,
            assumptions: global_state.assumptions,
            inspections: global_state.inspections.clone(),
            parts: Vec::new(),
            diagnostics: diag_report.diagnostics.clone(),
            limits: LimitsReport {
                max_steps_used: global_state.steps_used,
                peak_triangles: 0,
            },
        };
        return BuildOutput {
            diagnostic_report: diag_report,
            project_report,
            stl_files: Vec::new(),
            extra_files: Vec::new(),
            exit_code,
            stats: BuildStats::default(),
            part_stats: Vec::new(),
            estimates,
        };
    }

    let worker_results: Vec<(ItemBuildResult, f64)> = match opts.jobs {
        Some(1) => selected
            .iter()
            .map(|t| build_single_target_timed(&sf, &module, &global_state, t, &eval_opts, opts))
            .collect(),
        Some(n) if n > 1 => match rayon::ThreadPoolBuilder::new()
            .stack_size(64 * 1024 * 1024)
            .num_threads(n)
            .build()
        {
            Ok(pool) => pool.install(|| {
                selected
                    .par_iter()
                    .map(|t| {
                        build_single_target_timed(&sf, &module, &global_state, t, &eval_opts, opts)
                    })
                    .collect()
            }),
            Err(_) => selected
                .par_iter()
                .map(|t| {
                    build_single_target_timed(&sf, &module, &global_state, t, &eval_opts, opts)
                })
                .collect(),
        },
        _ => selected
            .par_iter()
            .map(|t| build_single_target_timed(&sf, &module, &global_state, t, &eval_opts, opts))
            .collect(),
    };

    let t_parts = std::time::Instant::now();
    let mut stl_files = Vec::new();
    let mut extra_files = Vec::new();
    let mut part_reports = Vec::new();
    let mut inspections = global_state.inspections.clone();
    let mut max_steps_used = global_state.steps_used;
    let mut peak_triangles = 0usize;

    let mut part_stats: Vec<PartStat> = Vec::new();
    for (res, ms) in worker_results {
        part_stats.push(PartStat {
            name: res
                .stl
                .as_ref()
                .map(|f| f.file_name.clone())
                .or_else(|| res.report.as_ref().map(|r| r.file.clone()))
                .unwrap_or_else(|| format!("target_{}", part_stats.len() + 1)),
            ms,
            triangles: res.triangles,
        });
        max_steps_used = max_steps_used.max(res.steps_used);
        peak_triangles = peak_triangles.max(res.triangles);
        inspections.extend(res.inspections);
        diagnostics.extend(res.diagnostics);
        extra_files.extend(res.extra);
        if let Some(stl) = res.stl {
            stl_files.push(stl);
        }
        if let Some(rep) = res.report {
            part_reports.push(rep);
        }
    }

    // BR-02: se il cancello blocca una parte, nessuna parte produce file.
    if diagnostics.iter().any(|d| {
        matches!(
            d.code.as_str(),
            "SLO-E9901" | "SLO-E9902" | "SLO-E9903" | "SLO-E9904" | "SLO-E9905" | "SLO-E9906"
        )
    }) {
        stl_files.clear();
        extra_files.clear();
    }

    let diag_report = Report::new(expansion.remap(diagnostics));
    let has_err =
        diag_report.summary.errors > 0 || (opts.deny_warnings && diag_report.summary.warnings > 0);

    let project_report = ProjectReport {
        sloth_version: COMPILER_VERSION.to_string(),
        meta: global_state.meta,
        process: ProcessReport::from_eval(&global_state.process_info, &global_state.process_params),
        params: global_state.params,
        assumptions: global_state.assumptions,
        inspections,
        parts: part_reports,
        diagnostics: diag_report.diagnostics.clone(),
        limits: LimitsReport {
            max_steps_used,
            peak_triangles,
        },
    };
    // E9910 = builtin dichiarato ma non implementato: bug del compilatore, exit 70.
    let exit_code = if diag_report
        .diagnostics
        .iter()
        .any(|d| d.code == "SLO-E9910")
    {
        70
    } else if has_err {
        1
    } else {
        0
    };
    let stats = BuildStats {
        front_ms: t_front.duration_since(t_start).as_secs_f64() * 1000.0,
        globals_ms: t_globals.duration_since(t_front).as_secs_f64() * 1000.0,
        parts_ms: t_parts.duration_since(t_globals).as_secs_f64() * 1000.0,
        total_ms: t_start.elapsed().as_secs_f64() * 1000.0,
    };
    BuildOutput {
        diagnostic_report: diag_report,
        project_report,
        stl_files,
        extra_files,
        exit_code,
        stats,
        part_stats,
        estimates: Vec::new(),
    }
}

/// Esito di una build interrotta dagli errori di espansione degli `use "file"` (M-60).
fn import_error_output(diagnostics: Vec<Diagnostic>) -> BuildOutput {
    let diag_report = Report::new(diagnostics);
    let proj = ProjectReport {
        sloth_version: COMPILER_VERSION.to_string(),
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
    BuildOutput {
        diagnostic_report: diag_report,
        project_report: proj,
        stl_files: Vec::new(),
        extra_files: Vec::new(),
        exit_code: 1,
        stats: BuildStats::default(),
        part_stats: Vec::new(),
        estimates: Vec::new(),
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

pub mod estimate;
