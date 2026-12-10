// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Suite di test end-to-end per i moduli P0 (M-03..M-08, M-11, M-15) e Milestone M1..M2 + M-13/M-14.

use sloth_core::{BuildOptions, build_source, check_source, format_source};
use sloth_diag::Severity;
use std::collections::{BTreeSet, HashMap};

const ARDUINO_ENCLOSURE_SRC: &str = include_str!("../../../examples/arduino_enclosure.sloth");

const CUBO_FORATO_SRC: &str = r#"
sloth 1.2;

meta {
    title: "Cubo Forato M1",
    author: "test",
    revision: "1.0",
};

param lato: Length = 20mm;
param foro_d: Length = 8mm;

part cubo_forato() {
    let base = box([lato, lato, 10mm], align: "bottom");
    let top = anchor(base, name: "top");
    let res = drill(base, at: top, d: tol(foro_d, pm: 0.1mm), depth: 12mm);
    inspect "Volume cubo forato", volume(res);
    res
}
"#;

const NEMA17_BRACKET_SRC: &str = r#"
sloth 1.2;

meta {
    title: "Staffa Motoriduttore NEMA-17 Rinforzata",
    author: "giallo",
    revision: "1.0",
};

param base_w: Length = 68mm;
param base_d: Length = 58mm;
param wall_t: Length = 5mm;
param motor_h: Length = 56mm;
param gusset_t: Length = 4mm;
param pilot_d: Length = 22mm;
param bolt_pitch: Length = 31mm;

const m3_clear: Dim = tol(3.2mm, plus: 0.15mm, minus: 0.0mm);
const m4_clear: Dim = tol(4.3mm, plus: 0.2mm, minus: 0.0mm);
const pilot_fit: Dim = tol(pilot_d, plus: 0.25mm, minus: 0.0mm);

fn gusset_rib(len_y: Length, height_z: Length, thickness: Length) -> Solid {
    let r = 0.6mm;
    let p0 = cylinder(h: thickness, r: r, align: "center");
    let p1 = move(p0, by: [0mm, len_y - r, 0mm]);
    let p2 = move(p0, by: [0mm, 0mm, height_z - r]);
    let tri_xy = hull([p0, p1, p2]);
    let oriented = rotate(tri_xy, by: [0deg, 90deg, 0deg]);
    move(oriented, by: [thickness * 0.5, 0mm, 0mm])
}

part nema17_bracket() {
    assert base_w > bolt_pitch + 24mm, "base_w troppo stretta per flangia e fazzoletti";
    assert motor_h > bolt_pitch * 0.5 + pilot_d * 0.5 + wall_t, "motor_h insufficiente";

    let base_plate = box([base_w, base_d, wall_t], align: "bottom");

    let wall_y = (base_d - wall_t) * 0.5;
    let front_wall = move(
        box([base_w - 0.1mm, wall_t, motor_h - 0.5mm], align: "bottom"),
        by: [0mm, wall_y, 0.5mm],
    );

    let rib_len = base_d - wall_t - 4mm;
    let rib_h = motor_h - wall_t - 4mm;
    let rib_raw = gusset_rib(len_y: rib_len, height_z: rib_h, thickness: gusset_t);
    let rib_x_off = (base_w - gusset_t) * 0.5 - 2mm;
    let left_rib = move(rib_raw, by: [-rib_x_off, -base_d * 0.5 + 3.8mm, wall_t - 0.3mm]);
    let right_rib = move(rib_raw, by: [rib_x_off, -base_d * 0.5 + 3.8mm, wall_t - 0.3mm]);

    let body = union([base_plate, front_wall, left_rib, right_rib]);

    let motor_frame = frame(
        origin: [0mm, base_d * 0.5 - wall_t, wall_t + motor_h * 0.5],
        x: [1mm, 0mm, 0mm],
        z: [0mm, -1mm, 0mm],
    );

    let with_pilot = drill(
        body,
        at: motor_frame,
        d: pilot_fit,
        depth: wall_t + 2mm,
        fit: "snug",
    );

    let half_p = bolt_pitch * 0.5;
    let with_motor_holes = drill(
        with_pilot,
        at: [
            shift(motor_frame, by: [-half_p, -half_p, 0mm]),
            shift(motor_frame, by: [half_p, -half_p, 0mm]),
            shift(motor_frame, by: [-half_p, half_p, 0mm]),
            shift(motor_frame, by: [half_p, half_p, 0mm]),
        ],
        d: m3_clear,
        depth: wall_t + 2mm,
        fit: "slide",
    );

    let top_face = anchor(base_plate, name: "top");
    let hole_x = (base_w * 0.5) - gusset_t - 9mm;
    let finished = drill(
        with_motor_holes,
        at: [
            shift(top_face, by: [-hole_x, -base_d * 0.5 + 10mm, 0mm]),
            shift(top_face, by: [hole_x, -base_d * 0.5 + 10mm, 0mm]),
            shift(top_face, by: [-hole_x, -base_d * 0.5 + 28mm, 0mm]),
            shift(top_face, by: [hole_x, -base_d * 0.5 + 28mm, 0mm]),
        ],
        d: m4_clear,
        depth: wall_t + 2mm,
        fit: "loose",
    );

    let m_grams = mass(finished);
    inspect "Massa stimata (PLA)", m_grams;
    inspect "Volume (mm3)", volume(finished);
    expect m_grams < 120g, "staffa superiore al budget di massa di 120g";

    finished
}
"#;

#[test]
fn m03_formatter_is_idempotent() {
    let first = format_source("cubo_forato.sloth", CUBO_FORATO_SRC).expect("first format");
    let second = format_source("cubo_forato.sloth", &first).expect("second format");
    assert_eq!(first, second, "formatter must be idempotent");
}

#[test]
fn m04_m05_type_and_dimension_errors_are_caught() {
    let bad_src = r#"
sloth 1.2;
part errata() {
    let x = 10mm + 5deg;
    box([x, 10mm, 10mm])
}
"#;
    let out = check_source("errata.sloth", bad_src, false, false);
    assert_eq!(out.exit_code, 1);
    assert!(out.report.summary.errors >= 1);
}

#[test]
fn milestone_m1_drilled_cube_builds_closed_manifold_stl_and_report() {
    let out = build_source(
        "cubo_forato.sloth",
        CUBO_FORATO_SRC,
        &BuildOptions::default(),
    );
    assert_eq!(
        out.exit_code, 0,
        "build failed: {:?}",
        out.diagnostic_report.diagnostics
    );
    assert_eq!(out.diagnostic_report.summary.errors, 0);
    assert_eq!(out.stl_files.len(), 1);
    assert_eq!(out.project_report.parts.len(), 1);

    let part = &out.project_report.parts[0];
    assert_eq!(part.name, "cubo_forato");
    assert!(
        part.is_closed_manifold,
        "drilled cube must be closed 2-manifold"
    );

    // Volume atteso con compensazione foro PLA (+0.20mm sul diametro -> d=8.2mm, r=4.1mm):
    // 20*20*10 - pi * 4.1^2 * 10 ~= 4000 - 528.10 = 3471.90 mm^3
    assert!(
        (part.volume_mm3 - 3471.9).abs() < 30.0,
        "unexpected volume_mm3: {}",
        part.volume_mm3
    );

    // Verifica integrità formato STL binario: 84 byte header + 50 byte per triangolo
    let expected_bytes = 84 + part.triangles * 50;
    assert_eq!(out.stl_files[0].bytes.len(), expected_bytes);
}

#[test]
fn milestone_m1_nema17_bracket_builds_with_overrides_and_inspections() {
    let mut overrides = HashMap::new();
    overrides.insert("base_w".to_string(), "70mm".to_string());

    let opts = BuildOptions {
        set_overrides: overrides,
        only: Some(BTreeSet::from(["nema17_bracket".to_string()])),
        deny_warnings: false,
        ..Default::default()
    };

    let out = build_source("nema17_bracket.sloth", NEMA17_BRACKET_SRC, &opts);
    assert_eq!(
        out.exit_code, 0,
        "nema17_bracket build failed: {:?}",
        out.diagnostic_report.diagnostics
    );
    assert_eq!(out.diagnostic_report.summary.errors, 0);
    assert_eq!(out.stl_files.len(), 1);
    assert_eq!(out.project_report.inspections.len(), 2);

    let part = &out.project_report.parts[0];
    assert_eq!(part.name, "nema17_bracket");
    assert!(
        part.mass_g < 120.0,
        "mass exceeds 120g budget: {}",
        part.mass_g
    );
    assert_eq!(out.stl_files[0].bytes.len(), 84 + part.triangles * 50);
}

#[test]
fn milestone_m2_arduino_enclosure_builds_base_and_lid() {
    let out = build_source(
        "arduino_enclosure.sloth",
        ARDUINO_ENCLOSURE_SRC,
        &BuildOptions::default(),
    );
    assert_eq!(
        out.exit_code, 0,
        "arduino_enclosure build failed: {:?}",
        out.diagnostic_report.diagnostics
    );
    assert_eq!(out.diagnostic_report.summary.errors, 0);
    assert_eq!(out.stl_files.len(), 2);
    assert_eq!(out.project_report.parts.len(), 2);

    let base = &out.project_report.parts[0];
    let lid = &out.project_report.parts[1];
    assert_eq!(base.name, "arduino_base");
    assert_eq!(lid.name, "arduino_lid");
    assert!(
        lid.is_closed_manifold,
        "arduino_lid must be closed 2-manifold"
    );
    assert!(base.mass_g < 80.0);
    assert_eq!(out.stl_files[0].bytes.len(), 84 + base.triangles * 50);
    assert_eq!(out.stl_files[1].bytes.len(), 84 + lid.triangles * 50);

    // Verifica campi DFAM e orientamento su arduino_enclosure (M-13 / M-14)
    assert_eq!(base.orientation.mode, "as-modeled");
    assert!(base.dfam.contact_area_mm2 > 1000.0);
    assert_eq!(base.dfam.components, 1);
    assert!(lid.dfam.contact_area_mm2 > 1000.0);
    assert_eq!(lid.dfam.components, 1);
    assert!(
        !out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.starts_with("FRM-P") && d.severity == Severity::Error),
        "unexpected blocking DFAM errors on arduino_enclosure: {:?}",
        out.diagnostic_report.diagnostics
    );
}

#[test]
fn m09_process_block_selects_material_profile() {
    let src = CUBO_FORATO_SRC.replace(
        "param lato",
        "process { material: \"petg\", nozzle: 0.6mm };\n\nparam lato",
    );
    let out = build_source("cubo_petg.sloth", &src, &BuildOptions::default());
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);
    let part = &out.project_report.parts[0];
    // hole_comp PETG = 0.07 (PLA = 0.05)
    assert!((part.tolerances[0].hole_comp - 0.07).abs() < 1e-9);
    assert!((part.tolerances[0].modeled - 8.14).abs() < 1e-9);
    let p = &out.project_report.process;
    assert_eq!(p.material, "petg");
    assert!((p.nozzle - 0.6).abs() < 1e-9);
    assert!((p.density_g_cm3 - 1.27).abs() < 1e-9);
}

#[test]
fn m09_unknown_material_warns_and_falls_back_to_pla() {
    let src = CUBO_FORATO_SRC.replace(
        "param lato",
        "process { material: \"nylon\" };\n\nparam lato",
    );
    let out = build_source("cubo_nylon.sloth", &src, &BuildOptions::default());
    assert_eq!(out.exit_code, 0);
    assert_eq!(out.project_report.process.material, "pla");
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.contains("W5301"))
    );
}

#[test]
fn m13_dfam_rules_positive_and_negative_fixtures() {
    // Fixture positiva: parallelepipedo solido con pareti spesse, buona base e nessun sbalzo
    let clean_src = r#"
sloth 1.2;
part clean_block() {
    box([40mm, 40mm, 20mm], align: "bottom")
}
"#;
    let clean_out = build_source("clean.sloth", clean_src, &BuildOptions::default());
    assert_eq!(clean_out.exit_code, 0);
    assert!(
        !clean_out
            .diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.starts_with("FRM-P")),
        "clean block should not trigger any FRM-P findings: {:?}",
        clean_out.diagnostic_report.diagnostics
    );

    // Fixture negativa: corpo flottante (P0008 -> Error), corpi disgiunti (P0009),
    // sbalzo marcato (P0002/P0003) e parete sottile (P0004/P0005)
    let bad_src = r#"
sloth 1.2;
part bad_part() {
    let thin_fin = box([0.3mm, 20mm, 15mm], align: "bottom");
    let overhang_cap = move(box([60mm, 20mm, 4mm], align: "bottom"), by: [0mm, 0mm, 15mm]);
    let floating = move(box([10mm, 10mm, 10mm], align: "bottom"), by: [60mm, 0mm, 5mm]);
    union([thin_fin, overhang_cap, floating])
}
"#;
    let bad_out = build_source("bad_dfam.sloth", bad_src, &BuildOptions::default());
    assert_eq!(
        bad_out.exit_code, 1,
        "{:?}",
        bad_out.diagnostic_report.diagnostics
    );
    let codes: Vec<&str> = bad_out
        .diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.as_str())
        .collect();
    assert!(
        codes.contains(&"FRM-P0008"),
        "expected FRM-P0008 in {codes:?}"
    );
    assert!(
        codes.contains(&"FRM-P0009"),
        "expected FRM-P0009 in {codes:?}"
    );
    assert!(
        codes.contains(&"FRM-P0002") || codes.contains(&"FRM-P0003"),
        "expected overhang/bridge finding in {codes:?}"
    );
    assert!(
        codes.contains(&"FRM-P0004") || codes.contains(&"FRM-P0005"),
        "expected thin-wall finding in {codes:?}"
    );

    // Verifica override DfamConfig (P0009 = "off" sopprime il rilievo sui corpi disgiunti)
    let mut cfg = sloth_core::dfam::DfamConfig::new();
    cfg.set("P0009", "off").expect("valid severity");
    let overridden = build_source(
        "bad_dfam_override.sloth",
        bad_src,
        &BuildOptions {
            dfam: cfg,
            ..Default::default()
        },
    );
    assert!(
        !overridden
            .diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-P0009")
    );
}

#[test]
fn m14_print_orient_auto_and_forbid_supports() {
    // T rovesciabile con cappello largo 60mm: in "auto" capovolge sulla faccia larga,
    // in "as-modeled" con supports: "forbid" scatena errore DFAM (FRM-P0002 o FRM-P0003)
    let src = r#"
sloth 1.2;

part tee_auto() {
    print { orient: "auto", supports: "forbid" };
    let stem = box([10mm, 10mm, 30mm], align: "bottom");
    let cap = move(box([60mm, 60mm, 5mm], align: "bottom"), by: [0mm, 0mm, 30mm]);
    stem + cap
}
"#;
    let out = build_source("tee_auto.sloth", src, &BuildOptions::default());
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);
    let part = &out.project_report.parts[0];
    assert_eq!(part.orientation.mode, "auto");
    assert!(
        part.dfam.overhang_area_mm2 < 1.0,
        "auto orientation should flip T-shape upside down to eliminate overhang: {}",
        part.dfam.overhang_area_mm2
    );

    let bad_src = src.replace(r#"orient: "auto""#, r#"orient: "as-modeled""#);
    let bad_out = build_source("tee_bad.sloth", &bad_src, &BuildOptions::default());
    assert_eq!(
        bad_out.exit_code, 1,
        "{:?}",
        bad_out.diagnostic_report.diagnostics
    );
    assert!(
        bad_out
            .diagnostic_report
            .diagnostics
            .iter()
            .any(|d| (d.code == "FRM-P0002" || d.code == "FRM-P0003")
                && d.severity == Severity::Error),
        "expected FRM-P0002/P0003 Error in {:?}",
        bad_out.diagnostic_report.diagnostics
    );
}
#[test]
fn m20_parallel_jobs_is_deterministic() {
    let opts_1 = BuildOptions {
        jobs: Some(1),
        ..Default::default()
    };
    let opts_4 = BuildOptions {
        jobs: Some(4),
        ..Default::default()
    };

    // Stesso nome file: finisce negli span dei diagnostici e quindi nel report.
    let out_1 = build_source("arduino.sloth", ARDUINO_ENCLOSURE_SRC, &opts_1);
    let out_4 = build_source("arduino.sloth", ARDUINO_ENCLOSURE_SRC, &opts_4);

    assert_eq!(out_1.exit_code, 0);
    assert_eq!(out_4.exit_code, 0);
    assert_eq!(out_1.stl_files.len(), out_4.stl_files.len());
    for (a, b) in out_1.stl_files.iter().zip(out_4.stl_files.iter()) {
        assert_eq!(a.file_name, b.file_name);
        assert_eq!(
            a.bytes, b.bytes,
            "STL output must be bit-identical across --jobs"
        );
    }
    assert_eq!(
        out_1.project_report.to_json_pretty().unwrap(),
        out_4.project_report.to_json_pretty().unwrap()
    );
    // Anche i diagnostici (ordine incluso) devono coincidere.
    assert_eq!(
        out_1.diagnostic_report.diagnostics.len(),
        out_4.diagnostic_report.diagnostics.len()
    );
}
#[test]
fn m20_per_artifact_limit_isolation() {
    let src = r#"
sloth 1.2;

part heavy_part() {
    let items = [for i in 0..500 { i }];
    box([20mm, 20mm, 10mm], align: "bottom")
}

part healthy_part() {
    box([15mm, 15mm, 10mm], align: "bottom")
}
"#;
    let mut limits = sloth_core::limits::LimitsConfig::new();
    limits.set("max_steps", "120").expect("valid limit");

    let opts = BuildOptions {
        limits,
        jobs: Some(2),
        ..Default::default()
    };
    let out = build_source("isolation.sloth", src, &opts);

    // Il build complessivo riporta errore (E9001 su heavy_part),
    // ma healthy_part viene isolatamente completato ed esportato.
    assert_eq!(out.exit_code, 1);
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-E9001")
    );
    assert_eq!(out.stl_files.len(), 1);
    assert_eq!(out.stl_files[0].file_name, "healthy_part.stl");
    assert_eq!(out.project_report.parts.len(), 1);
    assert_eq!(out.project_report.parts[0].name, "healthy_part");
}
#[test]
fn m05_param_range_accepts_quantities() {
    let src = r#"
sloth 1.2;

param w: Length = 20mm in 10mm..=50mm;
param a: Angle = 30deg in 0deg..=90deg;

part p() {
    box([w, 10mm, 10mm], align: "bottom")
}
"#;
    let out = build_source("param_range.sloth", src, &BuildOptions::default());
    assert!(
        !out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-E4010"),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);
}

#[test]
fn sprint8_named_argument_checks() {
    let run = |src: &str| {
        let out = build_source("named_args.sloth", src, &BuildOptions::default());
        let diags: Vec<(String, String)> = out
            .diagnostic_report
            .diagnostics
            .iter()
            .map(|d| (d.code.to_string(), d.message.to_string()))
            .collect();
        (out.exit_code, diags)
    };

    // Nome sconosciuto: errore con suggerimento.
    let (code, diags) = run(r#"
sloth 1.2;
part T { box(size: 10mm, algin: "center") }
"#);
    assert_eq!(code, 1, "{diags:?}");
    assert!(
        diags
            .iter()
            .any(|(c, m)| c.contains("E5311") && m.contains("did you mean `align`?")),
        "{diags:?}"
    );

    // Nome duplicato.
    let (code, diags) = run(r#"
sloth 1.2;
part T { box(size: 10mm, size: 20mm) }
"#);
    assert_eq!(code, 1, "{diags:?}");
    assert!(diags.iter().any(|(c, _)| c.contains("E5312")), "{diags:?}");

    // Chiamata corretta: nessun errore.
    let (code, diags) = run(r#"
sloth 1.2;
part T { box(size: 10mm, align: "center") }
"#);
    assert_eq!(code, 0, "{diags:?}");
    assert!(!diags.iter().any(|(c, _)| c.contains("E531")), "{diags:?}");
}

// ---------------------------------------------------------------------------
// M-27 fase 2c: dimensione propagata nel typeck (vettori, dot/norm, Qty / Qty)
// ---------------------------------------------------------------------------

fn typeck_errors(name: &str, src: &str) -> Vec<String> {
    let out = check_source(name, src, false, false);
    out.report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

#[test]
fn m27_dot_of_length_vectors_is_area() {
    let src = r#"
sloth 1.2;
part P() {
    let a = [1mm, 2mm, 3mm];
    let b = [4mm, 5mm, 6mm];
    let d: Area = dot(a, b);
    box([10mm, 10mm, 10mm])
}
"#;
    let errs = typeck_errors("dot_area.sloth", src);
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn m27_norm_of_length_vector_is_length() {
    let src = r#"
sloth 1.2;
part P() {
    let n: Length = norm([3mm, 4mm, 0mm]);
    box([n, 10mm, 10mm])
}
"#;
    let errs = typeck_errors("norm_length.sloth", src);
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn m27_length_over_length_is_num() {
    let src = r#"
sloth 1.2;
part P() {
    let r: Num = 10mm / 5mm;
    let w: Length = 2mm * r;
    box([w, 10mm, 10mm])
}
"#;
    let errs = typeck_errors("len_over_len.sloth", src);
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn m27_vec3_of_bare_numbers_is_not_a_length_vector() {
    let src = r#"
sloth 1.2;
part P() {
    let v: Vec3<Length> = vec3(1, 2, 3);
    box([10mm, 10mm, 10mm])
}
"#;
    let errs = typeck_errors("vec3_bare.sloth", src);
    assert!(
        !errs.is_empty(),
        "vec3(1, 2, 3) must not type as Vec3<Length>"
    );
}

#[test]
fn m27_vec3_length_times_length_is_vec3_area() {
    let ok = r#"
sloth 1.2;
part P() {
    let v: Vec3<Area> = [1mm, 2mm, 3mm] * 2mm;
    box([10mm, 10mm, 10mm])
}
"#;
    let errs = typeck_errors("vec_times_len_ok.sloth", ok);
    assert!(errs.is_empty(), "{errs:?}");

    let bad = r#"
sloth 1.2;
part P() {
    let v: Vec3<Length> = [1mm, 2mm, 3mm] * 2mm;
    box([10mm, 10mm, 10mm])
}
"#;
    let errs = typeck_errors("vec_times_len_bad.sloth", bad);
    assert!(
        !errs.is_empty(),
        "Vec3<Length> * Length is not Vec3<Length>"
    );
}

#[test]
fn m27_mixed_dimension_literal_is_rejected() {
    let bad = r#"
sloth 1.2;
part P() {
    let v = [1mm, 2deg];
    box([10mm, 10mm, 10mm])
}
"#;
    let errs = typeck_errors("mixed_literal.sloth", bad);
    assert!(errs.iter().any(|e| e.starts_with("FRM-E4001")), "{errs:?}");

    let ok = r#"
sloth 1.2;
part P() {
    let v = [1mm, 2mm];
    let z = [0, 5mm];
    box([v.x, v.y, z.y])
}
"#;
    let errs = typeck_errors("same_dim_literal.sloth", ok);
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn m27_for_body_vec2_literal_keeps_vec2() {
    // A: range, B: lista di Length, C: lista letterale con annotazione su r[0]
    let cases = [
        (
            "for_a.sloth",
            "sloth 1.2;\npart P() { let r = for i in 0..3 { [i * 2mm, 1mm] }; box([10mm, 10mm, 10mm]) }\n",
        ),
        (
            "for_b.sloth",
            "sloth 1.2;\npart P() { let xs = [1mm, 2mm, 3mm]; let r = for x in xs { [x, 1mm] }; box([10mm, 10mm, 10mm]) }\n",
        ),
        (
            "for_c.sloth",
            "sloth 1.2;\npart P() { let r = for x in [1mm, 2mm] { [x, x] }; let p: Vec2<Length> = r[0]; box([10mm, 10mm, 10mm]) }\n",
        ),
    ];
    for (name, src) in cases {
        let errs = typeck_errors(name, src);
        assert!(errs.is_empty(), "{name}: {errs:?}");
    }

    // Controllo negativo: l'annotazione su r[0] viene davvero verificata.
    let bad = "sloth 1.2;\npart P() { let r = for x in [1mm, 2mm] { [x, x] }; let p: Vec2<Area> = r[0]; box([10mm, 10mm, 10mm]) }\n";
    let errs = typeck_errors("for_bad.sloth", bad);
    assert!(
        !errs.is_empty(),
        "Vec2<Area> su r[0] dovrebbe essere rifiutato"
    );
}

#[test]
fn sprint8_p10_grid_pattern_align_is_validated() {
    let mk = |align: &str| {
        format!(
            "sloth 1.2;\npart P() {{ grid_pattern(box([2mm, 2mm, 2mm]), nx: 2, ny: 2, dx: 5mm, dy: 5mm, align: \"{align}\") }}\n"
        )
    };
    let ok = build_source("gp_ok.sloth", &mk("center"), &BuildOptions::default());
    assert_eq!(ok.exit_code, 0, "{:?}", ok.diagnostic_report.diagnostics);
    let bad = build_source("gp_bad.sloth", &mk("centre"), &BuildOptions::default());
    assert_ne!(bad.exit_code, 0);
    assert!(
        bad.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-E4013"),
        "{:?}",
        bad.diagnostic_report.diagnostics
    );
}

#[test]
fn sprint8_p10_trim_normal_respects_keep() {
    // box z 0..10, piano z = 5, normale +Z
    let default_src = r#"
sloth 1.2;
part P() {
    let res = trim(box([10mm, 10mm, 10mm]), normal: [0, 0, 1], offset: 5mm);
    assert bbox(res).max.z < 5.01mm, "default: deve restare la meta inferiore";
    res
}
"#;
    let out = build_source("trim_default.sloth", default_src, &BuildOptions::default());
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);

    let above_src = r#"
sloth 1.2;
part P() {
    let res = trim(box([10mm, 10mm, 10mm]), normal: [0, 0, 1], offset: 5mm, keep: "above");
    assert bbox(res).min.z > 4.99mm, "keep above: deve restare la meta superiore";
    res
}
"#;
    let out = build_source("trim_above.sloth", above_src, &BuildOptions::default());
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);
}

#[test]
fn m37_language_md_complete_sloth_blocks_compile() {
    let md_all = [
        include_str!("../../../docs/language.md"),
        include_str!("../../../docs/language-full.md"),
    ]
    .join("\n");
    let md = md_all.as_str();
    let mut blocks: Vec<String> = Vec::new();
    let mut cur: Option<String> = None;
    for line in md.lines() {
        if let Some(buf) = cur.as_mut() {
            if line.trim_end() == "```" {
                blocks.push(cur.take().unwrap());
            } else {
                buf.push_str(line);
                buf.push('\n');
            }
        } else if line.trim_end() == "```sloth" {
            cur = Some(String::new());
        }
    }
    // Compila solo i blocchi completi (iniziano con `sloth `); i frammenti sono saltati.
    let complete: Vec<&String> = blocks
        .iter()
        .filter(|b| b.trim_start().starts_with("sloth "))
        .collect();
    assert!(
        !complete.is_empty(),
        "nessun blocco completo in docs/language.md e language-full.md"
    );
    let mut failures = Vec::new();
    for (i, b) in complete.iter().enumerate() {
        let out = check_source(&format!("language_block_{i}.sloth"), b, false, false);
        if out.exit_code != 0 {
            let errs: Vec<String> = out
                .report
                .diagnostics
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect();
            failures.push(format!("blocco {i}: {errs:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ---- M-36 fase 13c: verifica anticipata degli argomenti dei builtin (end-to-end) ----

fn m36_codes(name: &str, src: &str) -> Vec<String> {
    let out = build_source(name, src, &BuildOptions::default());
    out.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.to_string())
        .collect()
}

#[test]
fn m36_unknown_named_argument_is_e5311() {
    let codes = m36_codes(
        "m36_unknown.sloth",
        "sloth 1.2;\nuse std::fasteners::*;\npart P() { box([10mm, 10mm, 10mm]) - screw_hole(\"M3\", depth: 3mm, kind: \"counterbore\") }\n",
    );
    assert!(codes.iter().any(|c| c.contains("E5311")), "{codes:?}");
}

#[test]
fn m36_positional_on_already_named_parameter_is_e5312() {
    let codes = m36_codes(
        "m36_dup.sloth",
        "sloth 1.2;\npart P() { box([2mm, 2mm, 2mm], size: [3mm, 3mm, 3mm]) }\n",
    );
    assert!(codes.iter().any(|c| c.contains("E5312")), "{codes:?}");
}

#[test]
fn m36_missing_required_argument_is_e5313() {
    let codes = m36_codes(
        "m36_missing.sloth",
        "sloth 1.2;\npart P() { rib(length: 20mm, height: 8mm) }\n",
    );
    assert!(codes.iter().any(|c| c.contains("E5313")), "{codes:?}");
}

#[test]
fn m36_diameter_and_radius_together_or_absent_is_e5313() {
    let both = m36_codes(
        "m36_both.sloth",
        "sloth 1.2;\npart P() { cylinder(h: 10mm, d: 4mm, r: 2mm) }\n",
    );
    assert!(both.iter().any(|c| c.contains("E5314")), "{both:?}");
    let none = m36_codes(
        "m36_none.sloth",
        "sloth 1.2;\npart P() { cylinder(h: 10mm) }\n",
    );
    assert!(none.iter().any(|c| c.contains("E5313")), "{none:?}");
}

#[test]
fn m36_too_many_positional_arguments_is_e5315() {
    let codes = m36_codes(
        "m36_extra.sloth",
        "sloth 1.2;\npart P() { box([2mm, 2mm, 2mm], \"center\", 3mm) }\n",
    );
    assert!(codes.iter().any(|c| c.contains("E5315")), "{codes:?}");
}

#[test]
fn m36_positional_after_named_binds_by_order() {
    let out = build_source(
        "m36_posafter.sloth",
        "sloth 1.2;\npart P() { let b = box(align: \"center\", [10mm, 20mm, 5mm]); assert bbox(b).size.y == 20mm, \"size\"; b }\n",
        &BuildOptions::default(),
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);
}

#[test]
fn m36_loft_at_accepts_two_and_three_sections() {
    let two = "circle(d: 20mm), circle(d: 10mm)";
    let three = "circle(d: 20mm), circle(d: 14mm), circle(d: 10mm)";
    let four = "circle(d: 20mm), circle(d: 14mm), circle(d: 12mm), circle(d: 10mm)";
    let cases = [
        (two, "[0mm, 10mm]"),
        (three, "[0mm, 5mm, 10mm]"),
        (four, "[0mm, 5mm, 8mm, 10mm]"),
    ];
    for (i, (secs, at)) in cases.iter().enumerate() {
        let src = format!("sloth 1.2;\npart P() {{ loft([{secs}], at: {at}) }}\n");
        let out = build_source(
            &format!("m36_loft_at_{i}.sloth"),
            &src,
            &BuildOptions::default(),
        );
        assert_eq!(
            out.exit_code, 0,
            "{at}: {:?}",
            out.diagnostic_report.diagnostics
        );
    }
}

#[test]
fn m36_loft_at_without_unit_is_e4012() {
    let codes = m36_codes(
        "m36_loft_at_bare.sloth",
        "sloth 1.2;\npart P() { loft([circle(d: 20mm), circle(d: 14mm), circle(d: 10mm)], at: [0, 5, 10]) }\n",
    );
    assert!(codes.iter().any(|c| c.contains("E4012")), "{codes:?}");
}

#[test]
fn m36_loft_at_four_without_unit_is_e4012() {
    let codes = m36_codes(
        "m36_loft_at_bare4.sloth",
        "sloth 1.2;\npart P() { loft([circle(d: 20mm), circle(d: 14mm), circle(d: 12mm), circle(d: 10mm)], at: [0, 5, 8, 10]) }\n",
    );
    assert!(codes.iter().any(|c| c.contains("E4012")), "{codes:?}");
}

// ---- M-36: funzioni utente allineate al registro ----

#[test]
fn m36_user_fn_binding_errors() {
    let pre = "sloth 1.2;\nfn f(a: Length) -> Length { a }\n";
    let cases = [
        ("f(b: 1mm)", "E5311"),
        ("f(1mm, a: 2mm)", "E5312"),
        ("f(1mm, 2mm)", "E5315"),
        ("f()", "E5313"),
    ];
    for (call, code) in cases {
        let src = format!("{pre}part P() {{ let x = {call}; box([x, x, x]) }}\n");
        let codes = m36_codes("m36_user.sloth", &src);
        assert!(codes.iter().any(|c| c.contains(code)), "{call}: {codes:?}");
    }
}

#[test]
fn m36_user_fn_positional_after_named_binds_by_order() {
    let out = build_source(
        "m36_user_order.sloth",
        "sloth 1.2;\nfn g(a: Length, x: Length) -> Length { a }\npart P() { let y = g(x: 1mm, 20mm); assert y == 20mm, \"a\"; box([y, y, y]) }\n",
        &BuildOptions::default(),
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);
}

#[test]
fn m36_user_part_binding_errors() {
    let pre = "sloth 1.2;\npart Knob(r: Length = 5mm) { cylinder(h: 4mm, r: r) }\n";
    let cases = [
        ("Knob(rr: 3mm)", "E5311"),
        ("Knob(1mm, 2mm)", "E5315"),
        ("Knob(1mm, r: 2mm)", "E5312"),
    ];
    for (call, code) in cases {
        let src = format!("{pre}part Q() {{ {call} }}\n");
        let codes = m36_codes("m36_part.sloth", &src);
        assert!(codes.iter().any(|c| c.contains(code)), "{call}: {codes:?}");
    }
    let out = build_source(
        "m36_part_ok.sloth",
        &format!("{pre}part Q() {{ Knob() }}\n"),
        &BuildOptions::default(),
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);
}

#[test]
fn m36_typeck_reads_the_bound_argument_not_the_first() {
    let ok = [
        "extrude(h: 5mm, rect([4mm, 4mm]))",
        "extrude(rect([4mm, 4mm]), h: 5mm)",
        "revolve(angle: 180deg, polygon([[0mm, 0mm], [3mm, 0mm], [3mm, 4mm]]))",
    ];
    for call in ok {
        let out = build_source(
            "m36_tc_ok.sloth",
            &format!("sloth 1.2;\npart P() {{ {call} }}\n"),
            &BuildOptions::default(),
        );
        let errs: Vec<_> = out
            .diagnostic_report
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect();
        assert!(errs.is_empty(), "{call}: {errs:?}");
    }
    let codes = m36_codes(
        "m36_tc_bad.sloth",
        "sloth 1.2;\npart P() { extrude(h: 5mm, box([1mm, 1mm, 1mm])) }\n",
    );
    assert!(codes.iter().any(|c| c.contains("E4010")), "{codes:?}");
}

#[test]
fn m36_typeck_transforms_return_the_bound_operand_type() {
    let ok = [
        "let a = move(by: [1mm, 0mm, 0mm], box([4mm, 4mm, 4mm])); a + box([2mm, 2mm, 2mm])",
        "let a = rotate(by: [0deg, 0deg, 90deg], box([4mm, 4mm, 4mm])); a + box([2mm, 2mm, 2mm])",
        "let a = scale(by: 2, box([4mm, 4mm, 4mm])); a + box([2mm, 2mm, 2mm])",
        "let a = linear_pattern(step: [5mm, 0mm, 0mm], count: 2, box([2mm, 2mm, 2mm])); a + box([1mm, 1mm, 1mm])",
        "let a = box([4mm, 4mm, 4mm]).move([1mm, 0mm, 0mm]); a + box([2mm, 2mm, 2mm])",
    ];
    for body in ok {
        let out = build_source(
            "m36_tc_xf.sloth",
            &format!("sloth 1.2;\npart P() {{ {body} }}\n"),
            &BuildOptions::default(),
        );
        let errs: Vec<_> = out
            .diagnostic_report
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect();
        assert!(errs.is_empty(), "{body}: {errs:?}");
    }
}

#[test]
fn m36_typeck_slice_on_list_is_a_list() {
    let out = build_source(
        "m36_tc_slice.sloth",
        "sloth 1.2;\npart P() { let t = for x in slice(range(0, 5, 1), 1, 3) { x }; box([2mm, 2mm, 2mm]) }\n",
        &BuildOptions::default(),
    );
    let errs: Vec<_> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn m36_enum_values_are_validated() {
    let bad = [
        "trim(box([4mm, 4mm, 4mm]), normal: [0, 0, 1], keep: \"abov\")",
        "hollow(box([10mm, 10mm, 10mm]), 2mm, open: \"topp\")",
        "symmetric(box([4mm, 4mm, 4mm]), axis: \"w\")",
        "box([4mm, 4mm, 4mm], align: \"lefft\")",
        "box([10mm, 10mm, 10mm]) - slot(w: 2mm, l: 4mm, depth: 3mm, fit: \"sung\")",
        "box([4mm, 4mm, 4mm], align: \"left-right\")",
        "box([10mm, 10mm, 10mm]) - screw_hole(\"M3\", depth: 3mm, head: \"countersunk\")",
    ];
    for body in bad {
        let codes = m36_codes(
            "m36_enum_bad.sloth",
            &format!("sloth 1.2;\nuse std::fasteners::*;\npart P() {{ {body} }}\n"),
        );
        assert!(
            codes.iter().any(|c| c.contains("E4013")),
            "{body}: {codes:?}"
        );
    }
    let good = [
        "trim(box([4mm, 4mm, 4mm]), normal: [0, 0, 1], offset: 2mm, keep: \"below\")",
        "hollow(box([10mm, 10mm, 10mm]), 2mm, open: \"top\")",
        "symmetric(box([4mm, 4mm, 4mm]), axis: \"y\")",
        "box([10mm, 10mm, 10mm]) - screw_hole(\"M3\", depth: 3mm, head: \"countersink\", clearance: \"loose\")",
    ];
    for body in good {
        let out = build_source(
            "m36_enum_ok.sloth",
            &format!("sloth 1.2;\nuse std::fasteners::*;\npart P() {{ {body} }}\n"),
            &BuildOptions::default(),
        );
        let errs: Vec<_> = out
            .diagnostic_report
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect();
        assert!(errs.is_empty(), "{body}: {errs:?}");
    }
}

#[test]
fn m36_wrong_optional_types_are_rejected() {
    let bad = [
        "box_with_lid(inner: [40mm, 30mm, 20mm], lip_h: \"4\").base",
        "cylinder(h: 10mm, d: 6mm, segments: 2.5mm)",
        "polar_pattern(box([2mm, 2mm, 2mm]), 4, axis: 5)",
        "box([4mm, 4mm, 4mm], align: 5)",
    ];
    for body in bad {
        let codes = m36_codes(
            "m36_type_bad.sloth",
            &format!("sloth 1.2;\nuse std::enclosure::*;\npart P() {{ {body} }}\n"),
        );
        assert!(
            codes.iter().any(|c| c.contains("E4010")),
            "{body}: {codes:?}"
        );
    }
}

#[test]
fn m36_dimension_of_length_and_angle_is_checked() {
    let cases = [
        ("cylinder(h: 45deg, d: 4mm)", "E4010"),
        (
            "rotate_about(box([4mm, 4mm, 4mm]), 5mm, [0, 0, 1])",
            "E4010",
        ),
        ("cylinder(h: 10, d: 4mm)", "E4012"),
    ];
    for (body, code) in cases {
        let codes = m36_codes(
            "m36_dim_bad.sloth",
            &format!("sloth 1.2;\npart P() {{ {body} }}\n"),
        );
        assert!(codes.iter().any(|c| c.contains(code)), "{body}: {codes:?}");
    }
}

#[test]
fn m36_overload_types_are_checked_on_the_right_signature() {
    let bad = [
        "extrude(slice(box(5mm), \"x\"), h: 1mm)",
        "extrude(slice(box(5mm), z: \"x\"), h: 1mm)",
    ];
    for body in bad {
        let codes = m36_codes(
            "m36_overload_bad.sloth",
            &format!("sloth 1.2;\npart P() {{ {body} }}\n"),
        );
        assert!(
            codes.iter().any(|c| c.contains("E4010")),
            "{body}: {codes:?}"
        );
    }
    let good = [
        "extrude(slice(box(5mm), 2mm), h: 1mm)",
        "extrude(slice(box(5mm), z: 2mm), h: 1mm)",
    ];
    for body in good {
        let codes = m36_codes(
            "m36_overload_ok.sloth",
            &format!("sloth 1.2;\npart P() {{ {body} }}\n"),
        );
        assert!(
            !codes
                .iter()
                .any(|c| c.contains("E4010") || c.contains("E531")),
            "{body}: {codes:?}"
        );
    }
}

#[test]
fn m36_move_rotate_ellipse_overloads_are_typed() {
    let bad = [
        "move(box(1mm), \"x\")",
        "rotate(box(1mm), 45)",
        "extrude(rotate(rect([4mm, 4mm]), 45), h: 1mm)",
        "extrude(ellipse(\"a\", 2mm), h: 1mm)",
    ];
    for body in bad {
        let codes = m36_codes(
            "m36_ovl2_bad.sloth",
            &format!("sloth 1.2;\npart P() {{ {body} }}\n"),
        );
        assert!(
            codes.iter().any(|c| c.contains("E401")),
            "{body}: {codes:?}"
        );
    }
    let good = [
        "extrude(ellipse([10mm, 6mm]), h: 1mm)",
        "extrude(ellipse(5mm, 3mm), h: 1mm)",
        "extrude(rotate(rect([4mm, 4mm]), 45deg), h: 1mm)",
        "extrude(move(rect([4mm, 4mm]), [1mm, 2mm]), h: 1mm)",
        "rotate(box(1mm), [0deg, 0deg, 45deg])",
    ];
    for body in good {
        let codes = m36_codes(
            "m36_ovl2_ok.sloth",
            &format!("sloth 1.2;\npart P() {{ {body} }}\n"),
        );
        assert!(
            !codes
                .iter()
                .any(|c| c.contains("E401") || c.contains("E531")),
            "{body}: {codes:?}"
        );
    }
}

fn m36_has_error(codes: &[String]) -> bool {
    codes.iter().any(|c| c.starts_with('E') || c.contains("-E"))
}

fn m36_expr_codes(expr: &str) -> Vec<String> {
    m36_codes(
        "m36_expr.sloth",
        &format!("sloth 1.2;\npart P() {{ let v = {expr}; box([2mm, 2mm, 2mm]) }}\n"),
    )
}

#[test]
fn m36_range_defaults_for_unitless_values() {
    for src in ["range(5)", "range(2, 5)", "range(0, 6, 2)"] {
        let codes = m36_expr_codes(src);
        assert!(!m36_has_error(&codes), "{src}: {codes:?}");
    }
}

#[test]
fn m36_range_with_unit_needs_step_e5120() {
    let codes = m36_expr_codes("range(5mm)");
    assert!(codes.iter().any(|c| c.contains("E5120")), "{codes:?}");
    let ok = m36_expr_codes("range(0mm, 5mm, 1mm)");
    assert!(!m36_has_error(&ok), "{ok:?}");
}

#[test]
fn m36_min_max_clamp_dimension_mismatch_is_e4001() {
    for src in ["min(5mm, 2deg)", "max(5mm, 2deg)", "clamp(5mm, 0deg, 10mm)"] {
        let codes = m36_expr_codes(src);
        assert!(
            codes.iter().any(|c| c.contains("E4001")),
            "{src}: {codes:?}"
        );
    }
}

#[test]
fn m36_min_max_clamp_accept_same_dimension_and_bare_zero() {
    for src in ["min(5mm, 2mm)", "max(0, 5mm)", "clamp(12mm, 0mm, 10mm)"] {
        let codes = m36_expr_codes(src);
        assert!(!m36_has_error(&codes), "{src}: {codes:?}");
    }
}

#[test]
fn m36_trig_requires_angle() {
    let bad = m36_expr_codes("sin(2)");
    assert!(
        bad.iter()
            .any(|c| c.contains("E4012") || c.contains("E4010")),
        "{bad:?}"
    );
    for src in ["sin(30deg)", "cos(60deg)", "tan(45deg)", "sin(0)"] {
        let codes = m36_expr_codes(src);
        assert!(!m36_has_error(&codes), "{src}: {codes:?}");
    }
}

#[test]
fn m36_area_overloads_accept_solid_and_shape2() {
    for src in ["area(rect([10mm, 10mm]))", "area(box([2mm, 2mm, 2mm]))"] {
        let codes = m36_expr_codes(src);
        assert!(!m36_has_error(&codes), "{src}: {codes:?}");
    }
    let bad = m36_expr_codes("area(5)");
    assert!(bad.iter().any(|c| c.contains("E4010")), "{bad:?}");
}

#[test]
fn m36_one_of_group_is_enforced_for_every_member() {
    // test di fumo: nessun nome sconosciuto (E5311); entrambi gli argomenti
    // -> E5314 (combinazione non valida), nessuno -> E5313 (mancante)
    // capsule e ngon hanno altri argomenti obbligatori: li passo, cosi' l'errore
    // riguarda solo il gruppo d/r
    for (call, extra) in [
        ("sphere", ""),
        ("capsule", "h: 10mm"),
        ("circle", ""),
        ("ngon", "n: 6"),
    ] {
        for (args, expected) in [("d: 4mm, r: 2mm", "E5314"), ("", "E5313")] {
            let all = [extra, args]
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let codes = m36_expr_codes(&format!("{call}({all})"));
            assert!(
                codes.iter().any(|c| c.contains(expected)),
                "{call}({args}): {codes:?}"
            );
            assert!(
                !codes.iter().any(|c| c.contains("E5311")),
                "{call}({args}): {codes:?}"
            );
        }
    }
}

// ---- M-36 fase 15: kind per liste tipizzate ----

#[test]
fn m36_union_requires_list_of_shapes() {
    for src in ["union([1, 2])", "intersection([1mm, 2mm])"] {
        let bad = m36_expr_codes(src);
        assert!(bad.iter().any(|c| c.contains("E4010")), "{src}: {bad:?}");
    }
    for src in [
        "union([box(10mm), box(5mm)])",
        "area(union([rect([4mm, 4mm]), circle(d: 3mm)]))",
    ] {
        let codes = m36_expr_codes(src);
        assert!(!m36_has_error(&codes), "{src}: {codes:?}");
    }
}

#[test]
fn m36_loft_at_dimension_is_checked_by_registry() {
    let secs = "circle(d: 20mm), circle(d: 14mm), circle(d: 10mm)";
    let cases = [
        ("[0deg, 5deg, 10deg]", "E4010"),
        ("[0mm, 5deg, 10mm]", "E4001"),
        ("[0, 5, 10]", "E4012"),
        ("\"x\"", "E4010"),
    ];
    for (at, code) in cases {
        let src = format!("sloth 1.2;\npart P() {{ loft([{secs}], at: {at}) }}\n");
        let codes = m36_codes("m36_loft_at_kind.sloth", &src);
        assert!(codes.iter().any(|c| c.contains(code)), "{at}: {codes:?}");
    }
}

#[test]
fn m27_runtime_vec_add_with_different_dimensions_is_e4001() {
    let mk = |expr: &str| {
        format!(
            "sloth 1.2;\npart T() {{\n    let l = [[1mm, 2mm], [1deg, 2deg], [3mm, 4mm]];\n    let v = {expr};\n    box([10mm, 10mm, 10mm], align: \"bottom\")\n}}\n"
        )
    };
    for expr in ["l[0] + l[1]", "l[0] - l[1]"] {
        let out = build_source("m27_rt.sloth", &mk(expr), &BuildOptions::default());
        assert!(
            out.diagnostic_report
                .diagnostics
                .iter()
                .any(|d| d.code == "FRM-E4001"),
            "{expr}: {:?}",
            out.diagnostic_report.diagnostics
        );
    }
    let ok = build_source(
        "m27_rt_ok.sloth",
        &mk("l[0] + l[2]"),
        &BuildOptions::default(),
    );
    assert_eq!(ok.exit_code, 0, "{:?}", ok.diagnostic_report.diagnostics);
}
