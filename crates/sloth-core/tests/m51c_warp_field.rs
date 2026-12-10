// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-51c1: `twist`/`taper`/`bend`/`shear`/`wave` accettano un `Field` oltre a un `Solid`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m51c.sloth", &src, &opts)
}

fn diags(o: &BuildOutput) -> String {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn hash_of(call: &str) -> String {
    let body =
        format!("let f = field_box([6mm, 4mm, 20mm]);\nfield_to_solid({call}, quality: \"draft\")");
    let o = build(&body);
    assert!(o.exit_code == 0, "{call}: {}", diags(&o));
    o.project_report.parts[0].ir_hash.clone()
}

#[test]
fn m51c_every_warp_accepts_a_field() {
    for call in [
        "twist(f, angle: 90deg, over: 20mm)",
        "taper(f, scale_end: 0.5, over: 20mm)",
        "bend(f, angle: 30deg, over: 20mm)",
        "shear(f, angle: 20deg)",
        "wave(f, amp: 1mm, period: 10mm)",
    ] {
        hash_of(call);
    }
}

#[test]
fn m51c_warp_method_call_and_named_first_argument() {
    let a = hash_of("f.twist(angle: 45deg, over: 20mm)");
    let b = hash_of("twist(s: f, angle: 45deg, over: 20mm)");
    let c = hash_of("twist(f, angle: 45deg, over: 20mm)");
    assert_eq!(a, c);
    assert_eq!(b, c);
}

#[test]
fn m51c_old_f_names_are_gone() {
    let o = build(
        "field_to_solid(f_twist(field_box([6mm, 4mm, 20mm]), angle: 45deg, over: 20mm), quality: \"draft\")",
    );
    assert!(o.exit_code != 0);
}

#[test]
fn m51c_warp_on_solid_still_works() {
    let o = build("twist(box([6mm, 4mm, 20mm]), angle: 45deg, over: 20mm)");
    assert!(o.exit_code == 0, "{}", diags(&o));
}
