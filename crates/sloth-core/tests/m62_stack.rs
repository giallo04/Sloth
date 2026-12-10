// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-62: regressione dello stack. Una build tipica (campi, booleane in catena, lambda,
//! pattern) deve completarsi anche in un thread da 1 MB, senza sfruttare lo stack da 256 MB
//! del thread principale della CLI.

use sloth_core::{BuildOptions, build_source};

const ONE_MB: usize = 1024 * 1024;

fn run_small_stack(src: String) -> (u8, String) {
    std::thread::Builder::new()
        .stack_size(ONE_MB)
        .spawn(move || {
            let mut opts = BuildOptions::default();
            opts.dfam.set_lenient(true);
            opts.jobs = Some(1);
            let o = build_source("stack.sloth", &src, &opts);
            let codes = o
                .diagnostic_report
                .diagnostics
                .iter()
                .map(|d| d.code.clone())
                .collect::<Vec<_>>()
                .join(",");
            (o.exit_code, codes)
        })
        .expect("thread")
        .join()
        .expect("lo stack da 1 MB non e' bastato (panic o overflow)")
}

#[test]
fn m62_chain_of_unions_builds_in_a_1mb_stack() {
    let body = "union(map(range(40), |i| move(box([4mm, 4mm, 4mm]), by: [i * 5mm, 0mm, 0mm])))";
    let (code, diags) = run_small_stack(format!("sloth 1.2;\npart P() {{ {body} }}\n"));
    assert_eq!(code, 0, "{diags}");
}

#[test]
fn m62_nested_booleans_build_in_a_1mb_stack() {
    let mut e = "box([20mm, 20mm, 20mm])".to_string();
    for i in 0..24 {
        e = format!(
            "({e} - move(sphere(r: 1mm), by: [{}mm, 10mm, 10mm]))",
            i % 18 + 1
        );
    }
    let (code, diags) = run_small_stack(format!("sloth 1.2;\npart P() {{ {e} }}\n"));
    assert_eq!(code, 0, "{diags}");
}

#[test]
fn m62_field_pipeline_builds_in_a_1mb_stack() {
    let body = r#"
    let a = field_sphere(r: 8mm);
    let b = move(field_sphere(r: 6mm), by: [8mm, 0mm, 0mm]);
    let c = smooth_union(a, b, k: 3mm);
    field_to_solid(c, quality: "draft")"#;
    let (code, diags) = run_small_stack(format!("sloth 1.2;\npart P() {{ {body} }}\n"));
    assert_eq!(code, 0, "{diags}");
}

#[test]
fn m62_recursive_user_function_is_rejected_not_a_stack_overflow() {
    let src =
        "sloth 1.2;\nfn f(n: Int) -> Int { f(n + 1) }\npart P() { let x = f(0); box(size: 5mm) }\n";
    let (code, diags) = run_small_stack(src.to_string());
    assert_ne!(code, 0, "una ricorsione infinita deve fallire");
    assert!(!diags.is_empty(), "serve un diagnostico, non un crash");
}
