//! Sincronia tra i builtin dichiarati dal resolver e quelli implementati dal runtime.
//!
//! Ogni builtin viene chiamato senza argomenti: un builtin implementato risponde con un
//! errore di argomenti mancanti, uno non implementato con `E9910`.

use crate::stdlib::{EvalContext, ProcessParams, call_builtin};
use forma_ir::IrArena;
use forma_kernel::FallbackMeshKernel;
use forma_resolve::builtins::{
    ENCLOSURE_EXPORTS, FASTENERS_EXPORTS, PRELUDE_BUILTINS, TEXT_EXPORTS, is_callable_builtin,
};

/// Builtin dichiarati ma non ancora implementati (M-25). Da svuotare.
///
/// Il test fallisce sia se un builtin non implementato manca qui, sia se un nome
/// elencato qui è stato nel frattempo implementato: la lista può solo ridursi.
///
/// Limite noto: l'overload `slice(Solid)` non è rilevabile chiamando senza argomenti
/// (vedi `core_fns::slice`, che risponde `E9910` solo con un argomento `Solid`).
const UNIMPLEMENTED: &[&str] = &[
    // Shape2: costruttori
    "rect",
    "circle",
    "ellipse",
    "ngon",
    "polygon",
    "slot2d",
    // Shape2: operazioni (scoperte dal test, il piano le dava "da riverificare")
    "extrude",
    "revolve",
    "offset",
    "round2",
    // solidi e operazioni 3D
    "capsule",
    "polyhedron",
    "trim",
    "project",
    "mesh",
    // costruttori arrotondati
    "rounded_box",
    "chamfer_box",
    // misure
    "center_of_mass",
    "min_distance",
    "overlap_volume",
    "no_overlap",
    "contains",
    "component_count",
    // fuori sprint (M-12)
    "text",
    "text2d",
    "text_cut",
];

fn declared_callable_builtins() -> Vec<&'static str> {
    PRELUDE_BUILTINS
        .iter()
        .chain(FASTENERS_EXPORTS)
        .chain(ENCLOSURE_EXPORTS)
        .chain(TEXT_EXPORTS)
        .copied()
        .filter(|n| is_callable_builtin(n))
        .collect()
}

#[test]
fn declared_builtins_match_runtime() {
    let mut arena = IrArena::new();
    let mut kernel = FallbackMeshKernel::new();
    let process = ProcessParams::default();
    let mut tolerances = Vec::new();

    let mut missing: Vec<&str> = Vec::new();
    for name in declared_callable_builtins() {
        let mut ctx = EvalContext {
            arena: &mut arena,
            kernel: &mut kernel,
            process: &process,
            tolerances: &mut tolerances,
        };
        if let Err(msg) = call_builtin(name, &[], &mut ctx) {
            if msg.starts_with("E9910") {
                missing.push(name);
            }
        }
    }
    missing.sort_unstable();

    let mut expected: Vec<&str> = UNIMPLEMENTED.to_vec();
    expected.sort_unstable();

    assert_eq!(
        missing, expected,
        "lista UNIMPLEMENTED non allineata al runtime"
    );
}

#[test]
fn core_names_are_not_in_unimplemented() {
    for n in crate::core_fns::NAMES {
        assert!(!UNIMPLEMENTED.contains(n), "`{n}` è implementato");
    }
}

#[test]
fn core_names_are_declared_by_resolver() {
    let declared = declared_callable_builtins();
    for n in crate::core_fns::NAMES {
        assert!(
            declared.contains(n),
            "`{n}` è nel runtime ma non nel resolver"
        );
    }
}

#[test]
fn unimplemented_names_are_declared_by_resolver() {
    let declared = declared_callable_builtins();
    for n in UNIMPLEMENTED {
        assert!(
            declared.contains(n),
            "`{n}` è in UNIMPLEMENTED ma il resolver non lo dichiara"
        );
    }
}
