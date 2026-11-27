use forma_builtins::{ENUMS, check_enum, find};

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
