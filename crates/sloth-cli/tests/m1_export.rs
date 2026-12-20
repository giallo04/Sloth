// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M1 (mesh chiuse): esportazione atomica e cancello di chiusura, un test per criterio.
//! Come difetto stabile si usano due cubi sovrapposti in un solo `polyhedron`
//! (`SLO-E9903`, auto-intersezioni): il kernel non li rifiuta e il cancello li vede.

use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../src/export.rs"]
#[allow(dead_code)]
mod export;

fn cube(off: i32) -> (String, String) {
    let pts: Vec<String> = [
        (0, 0, 0),
        (1, 0, 0),
        (1, 1, 0),
        (0, 1, 0),
        (0, 0, 1),
        (1, 0, 1),
        (1, 1, 1),
        (0, 1, 1),
    ]
    .iter()
    .map(|(x, y, z)| format!("[{}mm,{}mm,{}mm]", off + x * 10, off + y * 10, z * 10))
    .collect();
    (pts.join(","), String::new())
}

fn faces(base: usize) -> String {
    let q = |a: usize, b: usize, c: usize, d: usize| {
        let (a, b, c, d) = (a + base, b + base, c + base, d + base);
        format!("[{a},{b},{c}],[{a},{c},{d}]")
    };
    [
        q(0, 3, 2, 1),
        q(4, 5, 6, 7),
        q(0, 1, 5, 4),
        q(1, 2, 6, 5),
        q(2, 3, 7, 6),
        q(3, 0, 4, 7),
    ]
    .join(",")
}

/// Parte con un cubo sano.
fn good_part(name: &str) -> String {
    format!(
        "part {name}() {{\n    polyhedron([{}], [{}])\n}}\n",
        cube(0).0,
        faces(0)
    )
}

/// Parte con due cubi sovrapposti: auto-intersezioni.
fn bad_part(name: &str) -> String {
    format!(
        "part {name}() {{\n    polyhedron([{},{}], [{},{}])\n}}\n",
        cube(0).0,
        cube(5).0,
        faces(0),
        faces(8)
    )
}

fn model(parts: &[String]) -> String {
    format!("sloth 2.0;\n{}", parts.join("\n"))
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn sandbox(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sloth_m1_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn build(src: &Path, out: &Path, extra: &[&str]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_sloth"))
        .arg("build")
        .arg(src)
        .arg("--out")
        .arg(out)
        .args(extra)
        .output()
        .expect("avvio sloth");
    Run {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).into(),
        stderr: String::from_utf8_lossy(&o.stderr).into(),
    }
}

fn write_model(dir: &Path, parts: &[String]) -> PathBuf {
    let p = dir.join("m.sloth");
    std::fs::write(&p, model(parts)).unwrap();
    p
}

fn json(r: &Run) -> serde_json::Value {
    serde_json::from_str(&r.stdout).unwrap_or_else(|e| panic!("{e}: {}", r.stdout))
}

fn codes(v: &serde_json::Value) -> Vec<String> {
    v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap().to_string())
        .collect()
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

// --- US-01: cancello di chiusura ---

#[test]
fn m1_us01_ac01_closed_parts_export_with_closed_flag() {
    let d = sandbox("us01a1");
    let src = write_model(&d, &[good_part("A"), good_part("B")]);
    let r = build(&src, &d.join("out"), &["--format", "json"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let v = json(&r);
    for p in v["parts"].as_array().unwrap() {
        assert_eq!(p["is_closed_manifold"], true);
    }
    assert_eq!(files_in(&d.join("out")), ["A.stl", "B.stl", "report.json"]);
}

#[test]
fn m1_us01_ac03_self_intersection_blocks_every_file() {
    let d = sandbox("us01a3");
    let src = write_model(&d, &[bad_part("A")]);
    let r = build(&src, &d.join("out"), &["--format", "json"]);
    assert_eq!(r.code, 1);
    assert!(codes(&json(&r)).contains(&"SLO-E9903".to_string()));
    assert!(files_in(&d.join("out")).is_empty());
}

// --- US-02: messaggi di errore ---

#[test]
fn m1_us02_ac01_error_names_part_defect_count_and_position() {
    let d = sandbox("us02a1");
    let src = write_model(&d, &[bad_part("Scocca")]);
    let v = json(&build(&src, &d.join("out"), &["--format", "json"]));
    let diag = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["code"] == "SLO-E9903")
        .expect("SLO-E9903");
    assert!(diag["message"].as_str().unwrap().contains("Scocca"));
    assert_eq!(diag["data"]["part"], "Scocca");
    assert_eq!(diag["data"]["defect"], "self_intersections");
    assert!(diag["data"]["count"].as_u64().unwrap() > 0);
    assert_eq!(diag["data"]["position_mm"].as_array().unwrap().len(), 3);
}

// --- US-03: ricompilazione dopo la correzione ---

#[test]
fn m1_us03_ac01_fixing_the_model_produces_the_files() {
    let d = sandbox("us03a1");
    let out = d.join("out");
    let src = write_model(&d, &[bad_part("A")]);
    assert_eq!(build(&src, &out, &[]).code, 1);
    assert!(files_in(&out).is_empty());
    let src = write_model(&d, &[good_part("A")]);
    assert_eq!(build(&src, &out, &[]).code, 0);
    assert_eq!(files_in(&out), ["A.stl", "report.json"]);
}

#[test]
fn m1_us03_ac02_an_edit_that_breaks_the_mesh_is_reported_and_nothing_is_refreshed() {
    let d = sandbox("us03a2");
    let out = d.join("out");
    let src = write_model(&d, &[good_part("A")]);
    assert_eq!(build(&src, &out, &[]).code, 0);
    let stl_before = std::fs::read(out.join("A.stl")).unwrap();
    let src = write_model(&d, &[bad_part("A")]);
    let r = build(&src, &out, &["--format", "json"]);
    assert_eq!(r.code, 1);
    assert!(codes(&json(&r)).contains(&"SLO-E9903".to_string()));
    assert_eq!(std::fs::read(out.join("A.stl")).unwrap(), stl_before);
}

// --- US-04: scrittura atomica ---

#[test]
fn m1_us04_ac01_failed_build_leaves_no_new_file() {
    let d = sandbox("us04a1");
    let out = d.join("out");
    let src = write_model(&d, &[good_part("A"), bad_part("B")]);
    assert_eq!(build(&src, &out, &[]).code, 1);
    assert!(files_in(&out).is_empty(), "{:?}", files_in(&out));
}

#[test]
fn m1_us04_ac02_staging_lives_in_the_target_directory_and_disappears() {
    // Nome: `.sloth-tmp-<pid>-<ir_hash>`, dentro la cartella di destinazione (stesso volume).
    assert_eq!(
        export::staging_dir_name(42, "abc123"),
        ".sloth-tmp-42-abc123"
    );
    assert_eq!(export::ir_tag(["0123456789abcdef"]), "0123456789ab");
    let d = sandbox("us04a2");
    let out = d.join("out");
    let files = vec![("A.stl".to_string(), vec![1u8, 2, 3])];
    export::commit_atomic(&out, "t", &files).unwrap();
    assert_eq!(
        files_in(&out),
        ["A.stl"],
        "nessuna cartella temporanea residua"
    );
}

#[test]
fn m1_us04_ac02_write_failure_keeps_previous_files_and_leaves_no_temp_dir() {
    let d = sandbox("us04a3");
    let out = d.join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("A.stl"), b"vecchio A").unwrap();
    // La seconda parte non si puo' scrivere (sottocartella inesistente): fallisce tutto.
    let files = vec![
        ("A.stl".to_string(), b"nuovo A".to_vec()),
        ("sub/B.stl".to_string(), b"nuovo B".to_vec()),
    ];
    assert!(export::commit_atomic(&out, "t", &files).is_err());
    assert_eq!(std::fs::read(out.join("A.stl")).unwrap(), b"vecchio A");
    assert_eq!(
        files_in(&out),
        ["A.stl"],
        "nessuna cartella temporanea residua"
    );
}

// --- US-05: build multi-parte ---

#[test]
fn m1_us05_ac01_previous_files_survive_a_failed_build() {
    let d = sandbox("us05a1");
    let out = d.join("out");
    let src = write_model(&d, &[good_part("A")]);
    assert_eq!(build(&src, &out, &[]).code, 0);
    let before = std::fs::read(out.join("A.stl")).unwrap();
    let report_before = std::fs::read(out.join("report.json")).unwrap();
    let src = write_model(&d, &[good_part("A"), bad_part("B")]);
    assert_eq!(build(&src, &out, &[]).code, 1);
    assert_eq!(std::fs::read(out.join("A.stl")).unwrap(), before);
    assert_eq!(
        std::fs::read(out.join("report.json")).unwrap(),
        report_before
    );
    assert!(!out.join("B.stl").exists());
}

#[test]
fn m1_us05_ac02_failure_prints_msg02_when_old_files_exist() {
    let d = sandbox("us05a2");
    let out = d.join("out");
    let src = write_model(&d, &[good_part("A")]);
    assert_eq!(build(&src, &out, &[]).code, 0);
    let src = write_model(&d, &[bad_part("A")]);
    let r = build(&src, &out, &[]);
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains(export::MSG_STALE_FILES), "{}", r.stderr);
}

#[test]
fn m1_us05_ac03_second_part_open_fails_atomically_and_lists_all_parts() {
    let d = sandbox("us05a3");
    let out = d.join("out");
    let src = write_model(&d, &[good_part("A"), bad_part("B")]);
    let r = build(&src, &out, &["--format", "json"]);
    assert_eq!(r.code, 1);
    assert!(
        files_in(&out).is_empty(),
        "nessun file, nemmeno per la parte A"
    );
    let v = json(&r);
    let parts = v["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 2, "l'esito elenca tutte le parti");
    assert_eq!(parts[0]["defects"]["self_intersections"], 0);
    assert!(parts[1]["defects"]["self_intersections"].as_u64().unwrap() > 0);
    // Testo: stato per parte.
    let t = build(&src, &out, &[]);
    assert!(t.stderr.contains("A: chiusa"), "{}", t.stderr);
    assert!(t.stderr.contains("B: difettosa"), "{}", t.stderr);
}

// --- US-06: opzione --allow-open-mesh ---

#[test]
fn m1_us06_ac01_allow_open_mesh_exports_with_w9900_and_flag() {
    let d = sandbox("us06a1");
    let out = d.join("out");
    let src = write_model(&d, &[bad_part("A")]);
    let r = build(&src, &out, &["--allow-open-mesh", "--format", "json"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let v = json(&r);
    assert!(codes(&v).contains(&"SLO-W9900".to_string()));
    assert_eq!(v["parts"][0]["exported_defective"], true);
    assert!(out.join("A.stl").exists());
}

#[test]
fn m1_us06_ac03_lenient_alone_never_exports_a_defective_mesh() {
    let d = sandbox("us06a3");
    let out = d.join("out");
    let src = write_model(&d, &[bad_part("A")]);
    let r = build(&src, &out, &["--lenient", "--format", "json"]);
    assert_eq!(r.code, 1);
    assert!(codes(&json(&r)).contains(&"SLO-E9903".to_string()));
    assert!(files_in(&out).is_empty());
}

// --- US-07: report JSON ---

#[test]
fn m1_us07_ac01_report_has_closure_and_defect_counts_per_part() {
    let d = sandbox("us07a1");
    let src = write_model(&d, &[good_part("A")]);
    let v = json(&build(&src, &d.join("out"), &["--format", "json"]));
    let p = &v["parts"][0];
    assert_eq!(p["is_closed_manifold"], true);
    for k in [
        "free_edges",
        "non_manifold_edges",
        "self_intersections",
        "degenerate_triangles",
        "orientation",
    ] {
        assert_eq!(p["defects"][k], 0, "{k}");
    }
    assert!(p.get("exported_defective").is_none(), "solo se true");
}

#[test]
fn m1_us07_ac02_blocked_report_carries_code_part_position_and_help() {
    let d = sandbox("us07a2");
    let src = write_model(&d, &[bad_part("Scocca")]);
    let v = json(&build(&src, &d.join("out"), &["--format", "json"]));
    let diag = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["code"] == "SLO-E9903")
        .unwrap();
    assert_eq!(diag["data"]["part"], "Scocca");
    assert!(diag["data"]["position_mm"].is_array());
    assert!(!diag["help"].as_str().unwrap().is_empty(), "suggerimento");
}
