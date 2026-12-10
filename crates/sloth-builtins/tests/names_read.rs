// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-36: ogni nome di parametro dichiarato nel registro deve comparire come stringa
//! letterale nei sorgenti di `sloth-eval`; altrimenti nessun builtin puo' leggerlo.

use sloth_builtins::REGISTRY;
use std::collections::BTreeSet;

fn eval_sources() -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sloth-eval/src");
    let mut all = String::new();
    for e in std::fs::read_dir(dir).expect("sloth-eval/src") {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "rs") {
            all.push_str(&std::fs::read_to_string(p).unwrap());
        }
    }
    all
}

fn unread() -> Vec<String> {
    let src = eval_sources();
    let mut out = BTreeSet::new();
    for sig in REGISTRY {
        let Some(params) = sig.params else { continue };
        for p in params {
            if !src.contains(&format!("\"{}\"", p.name)) {
                out.insert(format!("{}({})", sig.name, p.name));
            }
        }
    }
    out.into_iter().collect()
}

/// `cargo test -p sloth-builtins --test names_read report -- --ignored --nocapture`
#[test]
#[ignore = "report manuale"]
fn report() {
    let u = unread();
    println!("{} parametri mai letti: {u:?}", u.len());
}
#[test]
fn every_declared_param_name_is_read_somewhere() {
    let u = unread();
    assert!(u.is_empty(), "parametri dichiarati ma mai letti: {u:?}");
}

/// Firme compatte dei soli parametri opzionali o nominati (input del test dinamico).
/// `cargo test -p sloth-builtins --test names_read dump -- --ignored --nocapture`
#[test]
#[ignore = "report manuale"]
fn dump() {
    for sig in REGISTRY {
        let Some(params) = sig.params else { continue };
        let opt: Vec<String> = params
            .iter()
            .filter(|p| p.pos.is_none() || p.default.is_some())
            .map(|p| {
                format!(
                    "{}:{:?}{}",
                    p.name,
                    p.kind,
                    p.default.map(|d| format!("={d}")).unwrap_or_default()
                )
            })
            .collect();
        if !opt.is_empty() {
            println!("{}: {}", sig.name, opt.join(", "));
        }
    }
}
