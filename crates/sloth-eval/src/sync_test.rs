// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Verifica che la tabella `UNIMPLEMENTED` corrisponda esattamente ai builtin noti al resolver
//! e ancora mancanti nel runtime.

use crate::stdlib::{EvalContext, ProcessParams, call_builtin};
use sloth_ir::IrArena;
use sloth_kernel::FallbackMeshKernel;
use sloth_resolve::builtins::{
    ENCLOSURE_EXPORTS, FASTENERS_EXPORTS, PRELUDE_BUILTINS, is_callable_builtin,
};

/// Lista chiusa dei builtin dichiarati ma ancora mancanti nel runtime (M-25).
/// Svuotare una voce alla volta man mano che vengono implementati; aggiungere non è permesso.
const UNIMPLEMENTED: &[&str] = &[];

fn all_declared() -> Vec<&'static str> {
    PRELUDE_BUILTINS
        .iter()
        .chain(FASTENERS_EXPORTS)
        .chain(ENCLOSURE_EXPORTS)
        .copied()
        .filter(|n| is_callable_builtin(n))
        .collect()
}

fn returns_e9910(name: &str) -> bool {
    let mut arena = IrArena::new();
    let mut kernel = FallbackMeshKernel::new();
    let proc = ProcessParams::default();
    let mut tolerances = Vec::new();
    let mut ctx = EvalContext {
        arena: &mut arena,
        kernel: &mut kernel,
        process: &proc,
        tolerances: &mut tolerances,
        base_dir: None,
        max_triangles: 1_000_000,
        max_cells: 8_000_000,
        field_anchors: &mut std::collections::BTreeMap::new(),
    };
    matches!(call_builtin(name, &[], &mut ctx), Err(msg) if msg.starts_with("E9910:"))
}

#[test]
fn unimplemented_names_are_declared_by_resolver() {
    let declared = all_declared();
    for &name in UNIMPLEMENTED {
        assert!(
            declared.contains(&name),
            "`{name}` is in UNIMPLEMENTED but not declared by resolver"
        );
    }
}

#[test]
fn declared_builtins_match_runtime() {
    for name in all_declared() {
        let missing = returns_e9910(name);
        let listed = UNIMPLEMENTED.contains(&name);
        assert_eq!(
            missing, listed,
            "`{name}`: runtime E9910={missing}, listed in UNIMPLEMENTED={listed}"
        );
    }
}

/// `UNIMPLEMENTED` e' vuota: il ramo `E9910` non e' piu' raggiungibile da codice utente valido,
/// ma resta il comportamento di `call_builtin` per un nome inesistente.
#[test]
fn unknown_builtin_name_returns_e9910() {
    assert!(returns_e9910("no_such_builtin_for_test"));
}

/// Il registro (M-36) e le liste del resolver devono dichiarare gli stessi builtin.
#[test]
fn registry_matches_resolver() {
    let mut declared: Vec<&str> = all_declared();
    declared.sort_unstable();
    declared.dedup();
    let mut registry: Vec<&str> = sloth_builtins::REGISTRY.iter().map(|s| s.name).collect();
    registry.sort_unstable();
    assert_eq!(declared, registry, "registro e resolver non coincidono");
}
