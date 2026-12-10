// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-51b: nomi di builtin usabili come variabili; `fn`/`part` con nome di builtin restano `E3005`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(src: &str) -> BuildOutput {
    build_source("m51b.sloth", src, &BuildOptions::default())
}

fn diags(o: &BuildOutput) -> String {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn ok(src: &str) {
    let o = build(src);
    assert!(o.exit_code == 0, "{}", diags(&o));
}

fn has_code(src: &str, code: &str) {
    let o = build(src);
    assert!(o.exit_code != 0, "atteso errore {code}");
    assert!(
        diags(&o).contains(code),
        "atteso {code}, trovato: {}",
        diags(&o)
    );
}

#[test]
fn m51b_let_named_like_a_builtin_still_calls_the_function() {
    ok("sloth 1.2;\npart P() {\n let scale = 2;\n scale(box([10mm, 10mm, 10mm]), by: scale)\n}\n");
    ok("sloth 1.2;\npart P() {\n let bend = 1mm;\n box([bend, bend, bend])\n}\n");
}

#[test]
fn m51b_method_call_ignores_a_variable_with_the_same_name() {
    ok(
        "sloth 1.2;\npart P() {\n let move = 1mm;\n box([5mm, 5mm, 5mm]).move([move, 0mm, 0mm])\n}\n",
    );
}

#[test]
fn m51b_param_and_const_named_like_builtins() {
    ok(
        "sloth 1.2;\nparam mix: Length = 5mm;\nconst edges = 2mm;\npart P() {\n box([mix, edges, 3mm])\n}\n",
    );
}

#[test]
fn m51b_fn_param_and_for_var_named_like_builtins() {
    ok(
        "sloth 1.2;\nfn f(path: Length) -> Solid {\n box([path, path, path])\n}\npart P() {\n f(5mm)\n}\n",
    );
    ok(
        "sloth 1.2;\npart P() {\n let l = for arc in [4mm, 6mm] { box([arc, arc, arc]) };\n union(l)\n}\n",
    );
}

#[test]
fn m51b_fn_and_part_cannot_take_a_builtin_name() {
    has_code(
        "sloth 1.2;\nfn bend() -> Solid {\n box([1mm, 1mm, 1mm])\n}\npart P() {\n box([1mm, 1mm, 1mm])\n}\n",
        "E3005",
    );
    has_code(
        "sloth 1.2;\npart mix() {\n box([1mm, 1mm, 1mm])\n}\n",
        "E3005",
    );
}

#[test]
fn m51b_calling_a_plain_variable_is_an_error() {
    has_code(
        "sloth 1.2;\npart P() {\n let x = 1mm;\n x(2mm)\n}\n",
        "E3002",
    );
}
