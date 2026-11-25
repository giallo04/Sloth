//! Suite di test end-to-end per i moduli P0 (M-03..M-08, M-11, M-15) e Milestone M1.

use forma_core::{BuildOptions, build_source, check_source, format_source};
use std::collections::{BTreeSet, HashMap};
const ARDUINO_ENCLOSURE_SRC: &str = include_str!("../../../examples/arduino_enclosure.forma");
const CUBO_FORATO_SRC: &str = r#"
forma 1.2;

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
forma 1.2;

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
    let first = format_source("cubo_forato.forma", CUBO_FORATO_SRC).expect("first format");
    let second = format_source("cubo_forato.forma", &first).expect("second format");
    assert_eq!(first, second, "formatter must be idempotent");
}

#[test]
fn m04_m05_type_and_dimension_errors_are_caught() {
    let bad_src = r#"
forma 1.2;
part errata() {
    let x = 10mm + 5deg;
    box([x, 10mm, 10mm])
}
"#;
    let out = check_source("errata.forma", bad_src, false, false);
    assert_eq!(out.exit_code, 1);
    assert!(out.report.summary.errors >= 1);
}

#[test]
fn milestone_m1_drilled_cube_builds_closed_manifold_stl_and_report() {
    let out = build_source(
        "cubo_forato.forma",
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

    let out = build_source("nema17_bracket.forma", NEMA17_BRACKET_SRC, &opts);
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
        "arduino_enclosure.forma",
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
}

#[test]
fn m09_process_block_selects_material_profile() {
    let src = CUBO_FORATO_SRC.replace(
        "param lato",
        "process { material: \"petg\", nozzle: 0.6mm };\n\nparam lato",
    );
    let out = build_source("cubo_petg.forma", &src, &BuildOptions::default());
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
    let out = build_source("cubo_nylon.forma", &src, &BuildOptions::default());
    assert_eq!(out.exit_code, 0);
    assert_eq!(out.project_report.process.material, "pla");
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.contains("W5301"))
    );
}