// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! La guida non deve citare un kernel `fallback` selezionabile: la CLI accetta solo auto|manifold.

const GUIDE: &str = include_str!("../../../docs/language-full.md");

#[test]
fn guide_does_not_advertise_a_fallback_kernel() {
    assert!(
        !GUIDE.contains("manifold|fallback"),
        "sez. 9 cita ancora --kernel fallback"
    );
    assert!(
        !GUIDE.contains("manifold/fallback"),
        "E6105 cita ancora l'altro kernel"
    );
    assert!(
        !GUIDE.contains("`manifold` or `fallback`"),
        "E6106 cita ancora fallback"
    );
}
#[test]
fn open_mesh_help_does_not_point_to_another_kernel() {
    const I18N: &str = include_str!("../../sloth-diag/src/i18n.rs");
    for src in [GUIDE, I18N] {
        assert!(
            !src.contains("try `--kernel manifold`"),
            "E9900/W9900 rimandano ancora a --kernel manifold"
        );
        assert!(
            !src.contains("prova `--kernel manifold`"),
            "E9900/W9900 rimandano ancora a --kernel manifold"
        );
        assert!(
            !src.contains("`fallback` BSP"),
            "testo obsoleto sul BSP fallback"
        );
        assert!(
            !src.contains("BSP `fallback`"),
            "testo obsoleto sul BSP fallback"
        );
    }
}
