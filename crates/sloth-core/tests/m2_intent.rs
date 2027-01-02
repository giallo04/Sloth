// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M2: default A9, primitiva unica A6, rampe O1, selettori O2, relazioni O3, intenzioni O4,
//! suggerimenti `SLO-I0002`/`I0003`, `idioms` e migrazione (BR-01: stesso `ir_hash`).

use sloth_core::idioms::mine;
use sloth_core::migrate::{migrate_source, migrate_source_with};
use sloth_core::{check_source, expand_source, ir_hashes};

fn v2(body: &str) -> String {
    format!("sloth 2.0;\npart P {{\n    {body}\n}}\n")
}

fn hash(body: &str) -> Vec<(String, String)> {
    let src = v2(body);
    ir_hashes("t.sloth", &src).unwrap_or_else(|r| panic!("{src}\n{:?}", r.diagnostics))
}

fn same(short: &str, long: &str) {
    assert_eq!(hash(short), hash(long), "{short}  <>  {long}");
}

fn codes(src: &str) -> Vec<String> {
    check_source("t.sloth", src, false, false)
        .report
        .diagnostics
        .iter()
        .map(|d| d.code.clone())
        .collect()
}

fn rejects(body: &str, code: &str) {
    let got = codes(&v2(body));
    assert!(got.iter().any(|c| c.ends_with(code)), "{body}: {got:?}");
}

fn expanded(body: &str) -> String {
    let src = v2(body);
    expand_source("t.sloth", &src).unwrap_or_else(|r| panic!("{src}\n{:?}", r.diagnostics))
}

#[test]
fn a9_primitives_are_centered_and_ground_puts_them_on_the_bed() {
    same("box(10)", "box(10, align: \"center\")");
    same("sphere(r: 5)", "sphere(r: 5, align: \"center\")");
    same("box(10).ground()", "box(10, align: \"bottom\")");
}

#[test]
fn a9_traps_are_errors() {
    rejects("cylinder(10, 5)", "E2017");
    rejects("extrude(ellipse([10, 5]), 2)", "E2017");
}

#[test]
fn a6_sphere_becomes_a_field_where_a_field_is_required() {
    same(
        "smooth_union([sphere(r: 5), box(6)], k: 1)",
        "smooth_union([field_sphere(r: 5), field_box(6)], k: 1)",
    );
    rejects(
        "let s = sphere(r: 5); smooth_union([s, box(6)], k: 1)",
        "E2021",
    );
}

#[test]
fn o1_two_value_ramp_on_tube() {
    same(
        "tube(path([[0, 0], [40, 0]]), r: [3, 1])",
        "pipe(path([[0, 0], [40, 0]]), r: 3, r_end: 1)",
    );
}

#[test]
fn o1_ramp_nodes_are_validated() {
    let long = expanded("tube(path([[0, 0], [40, 0]]), r: [3, 2@.4, 1])");
    assert!(long.contains("r_at") && long.contains("r_mid"), "{long}");
    hash("tube(path([[0, 0], [40, 0]]), r: [3, 2@.4, 1])");
    rejects("tube(path([[0, 0], [40, 0]]), r: [3, 2@1.4, 1])", "E2019");
    rejects(
        "tube(path([[0, 0], [40, 0]]), r: [3, 2@.6, 2@.4, 1])",
        "E2019",
    );
    rejects("sphere(r: [1, 2@.5, 3])", "E2019");
}

#[test]
fn o2_selectors_lower_to_edges() {
    same(
        "box(20).fillet(1, edges: vertical)",
        "box(20).fillet(1, edges: edges(box(20), dir: \"z\"))",
    );
    let long = expanded("box(20).fillet(1, edges: vertical & outer)");
    assert!(long.contains("union") && long.contains("within_"), "{long}");
    let long = expanded("box(20).chamfer(1, edges: top & convex)");
    assert!(long.contains("edges(") && !long.contains("union"), "{long}");
    hash("box(20).fillet(1, edges: top | bottom)");
}

#[test]
fn o2_empty_or_unknown_selectors_are_errors() {
    rejects("box(20).fillet(1, edges: top & bottom)", "E2018");
    rejects("box(20).fillet(1, edges: top | sideways)", "E2018");
    rejects("box(20).chamfer(1, edges: outer)", "E2018");
    rejects("box(2) & box(3)", "E2018");
}

#[test]
fn o3_relations_place_shapes_by_bounding_box() {
    same(
        "let a = box(10); box(4).beside(a, gap: 2)",
        "let a = box(10); box(4).at(9, 0, -3)",
    );
    hash("let a = box(10); box(4).flush(a.left)");
    hash("let a = box(10); box(4).centered(on: a.top)");
    rejects("box(4).flush(box(10))", "E2022");
}

#[test]
fn o4_hole_is_through_and_centered_by_default() {
    same("box(20).hole(d: 4)", "box(20).hole(d: 4, at: [[0, 0]])");
    same(
        "box(40, 30, 6).hole(M3, at: corners(6))",
        "box(40, 30, 6).hole(\"M3\", at: [[-14, -9], [14, -9], [-14, 9], [14, 9]])",
    );
    hash("box(40, 30, 6).hole(d: 3, at: grid(3, 2))");
    hash("box(40, 30, 6).hole(d: 3, at: ring(5, r: 10), head: counter)");
    hash("box(40, 30, 6).hole(d: 3, at: along(path([[-10, 0], [10, 0]]), 3))");
}

#[test]
fn o4_pocket_and_slot_cut_from_the_top() {
    same(
        "box(30, 30, 10).pocket([10, 8], depth: 3)",
        "box(30, 30, 10) - move(pocket([10, 8], depth: 3), by: [0, 0, 5])",
    );
    hash("box(30, 30, 10).slot(4, 12, depth: 2, at: [5, 0])");
}

#[test]
fn i0002_suggests_the_chain_and_i0003_flags_heavy_tables() {
    let nested = v2("move(rotate(scale(box(2), by: 2), by: [0, 0, 30]), by: [1, 0, 0])");
    assert!(codes(&nested).iter().any(|c| c == "SLO-I0002"));
    let short = v2("move(rotate(box(2), by: [0, 0, 30]), by: [1, 0, 0])");
    assert!(!codes(&short).iter().any(|c| c == "SLO-I0002"));

    let rows: Vec<String> = (0..80).map(|i| format!("[{i}, {i}, {i}]")).collect();
    let table = v2(&format!("hull([{}])", rows.join(", ")));
    assert!(codes(&table).iter().any(|c| c == "SLO-I0003"));
}

#[test]
fn idioms_ranks_clones_and_names_broken_files() {
    let clone =
        "sloth 2.0;\npart A { box(4, 4, 2).at(1, 2, 3) }\npart B { box(6, 6, 2).at(3, 2, 1) }\n";
    let files = vec![
        ("ok.sloth".to_string(), clone.to_string()),
        ("broken.sloth".to_string(), "sloth 2.0;\npart {".to_string()),
    ];
    let report = mine(&files);
    assert!(report.idioms.iter().any(|i| i.count == 2), "{report:?}");
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(report.skipped[0].0, "broken.sloth");
    assert_eq!(report, mine(&files));
}

#[test]
fn migrate_pins_the_old_defaults_and_keeps_the_hash() {
    let old = "sloth 1.2;\npart A() {\n    box([4mm, 4mm, 4mm]) + cylinder(6mm, 2mm)\n}\n";
    let new = migrate_source("t.sloth", old).unwrap();
    assert!(new.contains("align: \"bottom\""), "{new}");
    assert!(new.contains("d: 2"), "{new}");
    assert_eq!(
        ir_hashes("t.sloth", old).unwrap(),
        ir_hashes("t.sloth", &new).unwrap()
    );
}

#[test]
fn migrate_reports_what_it_cannot_do() {
    let old = "sloth 1.2;\npart A() {\n    extrude(ellipse([4mm, 2mm]), 1mm)\n}\n";
    let report = migrate_source("t.sloth", old).unwrap_err();
    assert!(report.diagnostics[0].message.contains("line 3"));
    assert!(report.diagnostics[0].help.contains("ellipse(rx, ry)"));
}

#[test]
fn compact_removes_redundant_units_from_2_0_files() {
    let src = v2("sphere(r: 5mm)");
    assert_eq!(migrate_source("t.sloth", &src).unwrap(), src);
    let out = migrate_source_with("t.sloth", &src, true).unwrap();
    assert!(out.contains("sphere(r: 5)"), "{out}");
}
