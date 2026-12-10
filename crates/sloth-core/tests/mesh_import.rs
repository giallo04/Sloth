// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Test end-to-end del builtin `mesh` (M-26).

use sloth_core::{BuildOptions, build_source};
use std::path::{Path, PathBuf};

const TET: &str = "v 0 0 0\nv 0 1 0\nv 1 0 0\nv 0 0 1\nf 1 2 3\nf 1 3 4\nf 1 4 2\nf 3 2 4\n";
const TET_FLIPPED: &str =
    "v 0 0 0\nv 0 1 0\nv 1 0 0\nv 0 0 1\nf 1 3 2\nf 1 4 3\nf 1 2 4\nf 3 4 2\n";
const TET_OPEN: &str = "v 0 0 0\nv 0 1 0\nv 1 0 0\nv 0 0 1\nf 1 2 3\nf 1 3 4\nf 1 4 2\n";
const TET_STL: &str = "solid t\n\
facet normal 0 0 0\nouter loop\nvertex 0 0 0\nvertex 0 1 0\nvertex 1 0 0\nendloop\nendfacet\n\
facet normal 0 0 0\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 0 1\nendloop\nendfacet\n\
facet normal 0 0 0\nouter loop\nvertex 0 0 0\nvertex 0 0 1\nvertex 0 1 0\nendloop\nendfacet\n\
facet normal 0 0 0\nouter loop\nvertex 1 0 0\nvertex 0 1 0\nvertex 0 0 1\nendloop\nendfacet\n\
endsolid t\n";

fn workdir(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sloth_mesh_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (n, c) in files {
        std::fs::write(dir.join(n), c).unwrap();
    }
    dir
}

fn error_codes(dir: &Path, mesh_call: &str) -> Vec<String> {
    let src = format!("sloth 1.2;\npart P {{ {mesh_call} }}\n");
    let file = dir.join("t.sloth");
    let out = build_source(file.to_str().unwrap(), &src, &BuildOptions::default());
    out.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.clone())
        .filter(|c| c.starts_with("FRM-E"))
        .collect()
}

#[test]
fn valid_obj_and_ascii_stl_import() {
    let dir = workdir("valid", &[("tet.obj", TET), ("tet.stl", TET_STL)]);
    assert!(error_codes(&dir, "mesh(\"tet.obj\")").is_empty());
    assert!(error_codes(&dir, "mesh(\"tet.stl\", scale: 10, unit: \"cm\")").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn flipped_mesh_is_straightened() {
    let dir = workdir("flipped", &[("f.obj", TET_FLIPPED)]);
    assert!(error_codes(&dir, "mesh(\"f.obj\")").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_mesh_is_rejected_with_e5322() {
    let dir = workdir("open", &[("o.obj", TET_OPEN)]);
    assert_eq!(error_codes(&dir, "mesh(\"o.obj\")"), vec!["FRM-E5322"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_file_and_escaping_paths_give_e5320() {
    let dir = workdir("paths", &[("tet.obj", TET)]);
    for call in [
        "mesh(\"nope.obj\")",
        "mesh(\"../tet.obj\")",
        "mesh(\"/etc/passwd\")",
        "mesh(\"\")",
    ] {
        assert_eq!(error_codes(&dir, call), vec!["FRM-E5320"], "{call}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unknown_format_and_bad_unit() {
    let dir = workdir("fmt", &[("x.txt", "hello"), ("tet.obj", TET)]);
    assert_eq!(error_codes(&dir, "mesh(\"x.txt\")"), vec!["FRM-E5321"]);
    assert_eq!(
        error_codes(&dir, "mesh(\"tet.obj\", unit: \"ft\")"),
        vec!["FRM-E4013"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imported_mesh_does_not_depend_on_the_path() {
    // Due cartelle diverse, stesso contenuto: la build deve avere lo stesso esito.
    let a = workdir("same_a", &[("tet.obj", TET)]);
    let b = workdir("same_b", &[("m.obj", TET)]);
    assert!(error_codes(&a, "mesh(\"tet.obj\")").is_empty());
    assert!(error_codes(&b, "mesh(\"m.obj\")").is_empty());
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}
