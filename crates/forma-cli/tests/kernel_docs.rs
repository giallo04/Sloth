//! La guida non deve citare un kernel `fallback` selezionabile: la CLI accetta solo auto|manifold.

const GUIDE: &str = include_str!("../../../docs/language-full.md");

#[test]
fn guide_does_not_advertise_a_fallback_kernel() {
    assert!(!GUIDE.contains("manifold|fallback"), "sez. 9 cita ancora --kernel fallback");
    assert!(!GUIDE.contains("manifold/fallback"), "E6105 cita ancora l'altro kernel");
    assert!(!GUIDE.contains("`manifold` or `fallback`"), "E6106 cita ancora fallback");
}