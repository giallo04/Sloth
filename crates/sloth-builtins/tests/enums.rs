// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_builtins::{ENUMS, check_enum, find};

#[test]
fn enum_table_points_to_real_parameters() {
    for (f, p, vals) in ENUMS {
        let sig = find(f).unwrap_or_else(|| panic!("`{f}` non e' nel registro"));
        let params = sig.params.expect("firma migrata");
        assert!(params.iter().any(|q| q.name == *p), "`{f}` non ha `{p}`");
        assert!(!vals.is_empty());
    }
}

#[test]
fn check_enum_accepts_and_suggests() {
    assert!(check_enum("trim", "keep", "below").is_ok());
    assert!(check_enum("trim", "altro", "x").is_ok());
    let e = check_enum("trim", "keep", "abov").unwrap_err();
    assert!(e.contains("did you mean \"above\""), "{e}");
}

#[test]
fn check_align_validates_tokens_and_axes() {
    use sloth_builtins::check_value;
    assert!(check_value("box", "align", "left-front-top").is_ok());
    assert!(check_value("box", "align", "center").is_ok());
    assert!(check_value("rect", "align", "left-bottom").is_ok());
    assert!(check_value("rect", "align", "front-bottom").is_err());
    let e = check_value("box", "align", "lefft").unwrap_err();
    assert!(e.contains("did you mean \"left\""), "{e}");
    assert!(check_value("box", "align", "left-right").is_err());
    assert!(check_value("grid_pattern", "align", "corner").is_ok());
    assert!(check_value("grid_pattern", "align", "left").is_err());
}

#[test]
fn check_fit_validates_names() {
    use sloth_builtins::check_value;
    assert!(check_value("slot", "fit", "snug").is_ok());
    let e = check_value("nut_trap", "fit", "sung").unwrap_err();
    assert!(e.contains("did you mean \"snug\""), "{e}");
    assert!(check_value("hole", "fit", "tight").is_err());
}
