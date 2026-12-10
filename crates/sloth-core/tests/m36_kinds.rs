// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-36 fase 16: ritorni tipizzati delle misure nel registro.

use sloth_builtins::find_all;

#[test]
fn m36_measure_returns_are_typed() {
    let want = [
        ("bbox", "BBox"),
        ("volume", "Volume"),
        ("area", "Area"),
        ("mass", "Mass"),
    ];
    for (name, kind) in want {
        let mut seen = 0;
        for sig in find_all(name) {
            seen += 1;
            assert_eq!(format!("{:?}", sig.ret), kind, "ritorno di `{name}`");
        }
        assert!(seen > 0, "`{name}` non e' nel registro");
    }
}
