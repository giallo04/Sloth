//! Verifica che la tabella `UNIMPLEMENTED` corrisponda esattamente ai builtin noti al resolver
//! e ancora mancanti nel runtime.

use crate::stdlib::{EvalContext, ProcessParams, call_builtin};
use forma_ir::IrArena;
use forma_kernel::FallbackMeshKernel;
use forma_resolve::builtins::{
    ENCLOSURE_EXPORTS, FASTENERS_EXPORTS, PRELUDE_BUILTINS, TEXT_EXPORTS, is_callable_builtin,
};

/// Lista chiusa dei builtin dichiarati ma ancora mancanti nel runtime (M-25).
/// Svuotare una voce alla volta man mano che vengono implementati; aggiungere non è permesso.
const UNIMPLEMENTED: &[&str] = &[
    "mesh",
    "trim",
    "project",
    "rounded_box",
    "chamfer_box",
    "center_of_mass",
    "min_distance",
    "overlap_volume",
    "no_overlap",
    "contains",
    "component_count",
    "text",
    "text2d",
    "text_cut",
];

fn all_declared() -> Vec<&'static str> {
    PRELUDE_BUILTINS
        .iter()
        .chain(FASTENERS_EXPORTS)
        .chain(ENCLOSURE_EXPORTS)
        .chain(TEXT_EXPORTS)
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
