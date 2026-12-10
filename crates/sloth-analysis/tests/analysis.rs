// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_analysis::orient::{self, OrientMode};
use sloth_analysis::plate::{self, PlateItem};
use sloth_analysis::{DfamParams, Finding, Level, analyze};
use sloth_kernel::{Mesh, Vec3};

fn params() -> DfamParams {
    DfamParams::new([256.0, 256.0, 256.0], 0.4, 45.0, 10.0)
}

/// Parallelepipedo con normali uscenti (antiorario visto dall'esterno).
fn boxm(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Mesh {
    let v = |x, y, z| Vec3::new(x, y, z);
    let vertices = vec![
        v(x0, y0, z0),
        v(x1, y0, z0),
        v(x1, y1, z0),
        v(x0, y1, z0),
        v(x0, y0, z1),
        v(x1, y0, z1),
        v(x1, y1, z1),
        v(x0, y1, z1),
    ];
    let triangles = vec![
        [0, 2, 1],
        [0, 3, 2], // -z
        [4, 5, 6],
        [4, 6, 7], // +z
        [0, 1, 5],
        [0, 5, 4], // -y
        [2, 3, 7],
        [2, 7, 6], // +y
        [1, 2, 6],
        [1, 6, 5], // +x
        [3, 0, 4],
        [3, 4, 7], // -x
    ];
    Mesh::new(vertices, triangles)
}

fn merge(a: &Mesh, b: &Mesh) -> Mesh {
    let mut m = a.clone();
    let base = m.vertices.len() as u32;
    m.vertices.extend_from_slice(&b.vertices);
    for t in &b.triangles {
        m.triangles.push([t[0] + base, t[1] + base, t[2] + base]);
    }
    m
}

/// Prisma lungo X su un profilo convesso antiorario nel piano (Y, Z).
fn prism(profile: &[(f64, f64)], len: f64) -> Mesh {
    let n = profile.len() as u32;
    let mut vertices = Vec::new();
    for &(y, z) in profile {
        vertices.push(Vec3::new(0.0, y, z));
    }
    for &(y, z) in profile {
        vertices.push(Vec3::new(len, y, z));
    }
    let mut tris = Vec::new();
    for i in 0..n {
        let (a0, b0) = (i, (i + 1) % n);
        let (a1, b1) = (a0 + n, b0 + n);
        tris.push([a0, b0, b1]);
        tris.push([a0, b1, a1]);
    }
    for k in 1..n - 1 {
        tris.push([n, n + k, n + k + 1]); // cap +X
        tris.push([0, k + 1, k]); // cap -X
    }
    Mesh::new(vertices, tris)
}

fn codes(f: &[Finding]) -> Vec<&'static str> {
    f.iter().map(|x| x.code).collect()
}

fn placed(mut m: Mesh) -> Mesh {
    m.place_on_bed_centered();
    m
}

#[test]
fn clean_cube_has_no_findings() {
    let r = analyze(&placed(boxm(0.0, 0.0, 0.0, 20.0, 20.0, 20.0)), &params());
    assert!(r.findings.is_empty(), "{:?}", codes(&r.findings));
    assert!((r.summary.contact_area_mm2 - 400.0).abs() < 1e-9);
    assert_eq!(r.summary.components, 1);
    assert!((r.summary.min_wall_mm - 20.0).abs() < 1e-3);
    assert_eq!(r.summary.overhang_area_mm2, 0.0);
}

#[test]
fn slab_on_stem_is_a_bridge() {
    let m = merge(
        &boxm(-4.0, -4.0, 0.0, 4.0, 4.0, 10.0),
        &boxm(-20.0, -20.0, 10.0, 20.0, 20.0, 15.0),
    );
    let r = analyze(&placed(m), &params());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "P0003")
        .expect("P0003");
    assert!((f.measured - 40.0).abs() < 1e-6, "span {}", f.measured);
    assert_eq!(f.level, Level::Warning);
    assert!(r.summary.overhang_area_mm2 > 1000.0);
    assert!(!codes(&r.findings).contains(&"P0002"));
    // con supports: forbid diventa errore
    let mut p = params();
    p.supports_forbid = true;
    let r = analyze(
        &placed(merge(
            &boxm(-4.0, -4.0, 0.0, 4.0, 4.0, 10.0),
            &boxm(-20.0, -20.0, 10.0, 20.0, 20.0, 15.0),
        )),
        &p,
    );
    assert_eq!(
        r.findings.iter().find(|f| f.code == "P0003").unwrap().level,
        Level::Error
    );
    // ponte corto: nessun diagnostico
    let short = merge(
        &boxm(-4.0, -4.0, 0.0, 4.0, 4.0, 10.0),
        &boxm(-4.5, -4.5, 10.0, 4.5, 4.5, 15.0),
    );
    let r = analyze(&placed(short), &params());
    assert!(
        !codes(&r.findings).contains(&"P0003"),
        "{:?}",
        codes(&r.findings)
    );
}

#[test]
fn steep_overhang_is_flagged_and_threshold_respected() {
    let profile = [(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (-20.0, 10.0)];
    let m = placed(prism(&profile, 10.0));
    let r = analyze(&m, &params());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "P0002")
        .expect("P0002");
    assert!((f.measured - 63.4349).abs() < 1e-3, "alpha {}", f.measured);
    let mut p = params();
    p.overhang_deg = 70.0;
    assert!(!codes(&analyze(&m, &p).findings).contains(&"P0002"));
}

#[test]
fn thin_plate_and_narrow_gap() {
    let r = analyze(&placed(boxm(0.0, 0.0, 0.0, 40.0, 40.0, 0.5)), &params());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "P0004")
        .expect("P0004");
    assert!((f.measured - 0.5).abs() < 1e-3);
    assert!((r.summary.min_wall_mm - 0.5).abs() < 1e-3);

    let two = merge(
        &boxm(0.0, 0.0, 0.0, 20.0, 20.0, 20.0),
        &boxm(20.2, 0.0, 0.0, 40.2, 20.0, 20.0),
    );
    let r = analyze(&two, &params());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "P0005")
        .expect("P0005");
    assert!((f.measured - 0.2).abs() < 1e-3, "gap {}", f.measured);
}

#[test]
fn floating_body_and_multiple_bodies() {
    let m = merge(
        &boxm(0.0, 0.0, 0.0, 20.0, 20.0, 10.0),
        &boxm(0.0, 0.0, 30.0, 20.0, 20.0, 40.0),
    );
    let r = analyze(&m, &params());
    let c = codes(&r.findings);
    assert!(c.contains(&"P0008"), "{c:?}");
    assert!(c.contains(&"P0009"), "{c:?}");
    assert_eq!(r.summary.components, 2);
    let mut p = params();
    p.bodies_single = false;
    assert!(!codes(&analyze(&m, &p).findings).contains(&"P0009"));
}

#[test]
fn build_volume_first_layer_and_stability() {
    let r = analyze(&placed(boxm(0.0, 0.0, 0.0, 300.0, 20.0, 20.0)), &params());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "P0001")
        .expect("P0001");
    assert_eq!(f.level, Level::Error);
    assert!((f.measured - 300.0).abs() < 1e-9);

    // nessun appoggio: cubo sollevato
    let r = analyze(&boxm(0.0, 0.0, 5.0, 20.0, 20.0, 25.0), &params());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "P0006")
        .expect("P0006");
    assert_eq!(f.level, Level::Error);

    // colonna snella: H/√A = 100/√100 = 10 > 4
    let r = analyze(&placed(boxm(0.0, 0.0, 0.0, 10.0, 10.0, 100.0)), &params());
    assert!(codes(&r.findings).contains(&"P0007"));
}

#[test]
fn analysis_is_deterministic() {
    let m = placed(merge(
        &boxm(-4.0, -4.0, 0.0, 4.0, 4.0, 10.0),
        &boxm(-20.0, -20.0, 10.0, 20.0, 20.0, 15.0),
    ));
    assert_eq!(analyze(&m, &params()), analyze(&m, &params()));
}

#[test]
fn rotation_to_up_maps_vector_to_z() {
    for u in [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, -1.0, 0.0),
        Vec3::new(0.3, -0.5, 0.8),
        Vec3::new(-1.0, 2.0, -3.0),
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(0.0, 0.0, 2.0),
    ] {
        let r = orient::rotation_to_up(u);
        let un = u.normalize();
        let out = [
            r[0][0] * un.x + r[0][1] * un.y + r[0][2] * un.z,
            r[1][0] * un.x + r[1][1] * un.y + r[1][2] * un.z,
            r[2][0] * un.x + r[2][1] * un.y + r[2][2] * un.z,
        ];
        assert!(
            out[0].abs() < 1e-9 && out[1].abs() < 1e-9 && (out[2] - 1.0).abs() < 1e-9,
            "{u:?} -> {out:?}"
        );
        // ortonormale, det +1
        let det = r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
            - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
            + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]);
        assert!((det - 1.0).abs() < 1e-9);
    }
}

#[test]
fn auto_orient_flips_mushroom_cap_onto_the_bed() {
    let m = merge(
        &boxm(-4.0, -4.0, 0.0, 4.0, 4.0, 10.0),
        &boxm(-20.0, -20.0, 10.0, 20.0, 20.0, 15.0),
    );
    let p = params();
    let as_is = analyze(&placed(m.clone()), &p);
    assert!(codes(&as_is.findings).contains(&"P0003"));

    let (rot, o) = orient::orient(&m, &OrientMode::Auto, &p);
    assert_eq!(o.mode, "auto");
    assert!((o.rotation[2][2] + 1.0).abs() < 1e-9, "{:?}", o.rotation);
    let after = analyze(&placed(rot), &p);
    assert!(
        !codes(&after.findings).contains(&"P0003"),
        "{:?}",
        codes(&after.findings)
    );

    // deterministico
    let (_, o2) = orient::orient(&m, &OrientMode::Auto, &p);
    assert_eq!(o, o2);
    // as-modeled e vettore
    let (same, o) = orient::orient(&m, &OrientMode::AsModeled, &p);
    assert_eq!((same, o.mode.as_str()), (m.clone(), "as-modeled"));
    let (_, o) = orient::orient(&m, &OrientMode::Up([0.0, 0.0, -1.0]), &p);
    assert_eq!(o.mode, "vector");
    assert!((o.rotation[2][2] + 1.0).abs() < 1e-9);
}

fn item(name: &str, copy: u32, w: f64, d: f64) -> PlateItem {
    PlateItem {
        name: name.into(),
        copy,
        w,
        d,
    }
}

#[test]
fn plate_packs_rows_and_centers_layout() {
    let items = vec![
        item("A", 0, 50.0, 50.0),
        item("A", 1, 50.0, 50.0),
        item("A", 2, 50.0, 50.0),
        item("B", 0, 40.0, 30.0),
    ];
    let l = plate::pack(&items, [180.0, 180.0], 5.0);
    assert!(!l.overflow);
    // ordinati per area decrescente, poi nome, poi copia
    let names: Vec<_> = l
        .placements
        .iter()
        .map(|p| (p.name.as_str(), p.copy))
        .collect();
    assert_eq!(names, vec![("A", 0), ("A", 1), ("A", 2), ("B", 0)]);
    // 3 × 50 + 2 × 5 = 160 ≤ 175 nella prima riga; B va a capo
    assert!(l.placements[0].y == l.placements[2].y);
    assert!(l.placements[3].y > l.placements[0].y);
    // riga 1: x da 2.5 a 162.5 (160 mm); riga 2 (B) a y = 57.5; altezza totale 85 mm
    assert!(
        (l.size[0] - 160.0).abs() < 1e-9 && (l.size[1] - 85.0).abs() < 1e-9,
        "{:?}",
        l.size
    );
    // layout centrato sull'origine: centro bbox (82.5, 45) → primo oggetto a (-55, -17.5)
    assert!((l.placements[0].x + 55.0).abs() < 1e-9 && (l.placements[0].y + 17.5).abs() < 1e-9);
    assert!((l.placements[3].y - 27.5).abs() < 1e-9);
}

#[test]
fn plate_reports_overflow() {
    let items: Vec<_> = (0..9).map(|i| item("Big", i, 100.0, 100.0)).collect();
    let l = plate::pack(&items, [220.0, 220.0], 5.0);
    assert!(l.overflow);
    assert!(l.placements.iter().any(|p| p.overflow));
    assert!(!l.placements[0].overflow);
    // un solo oggetto più largo del letto
    assert!(plate::pack(&[item("X", 0, 300.0, 10.0)], [220.0, 220.0], 5.0).overflow);
    assert!(plate::pack(&[], [220.0, 220.0], 5.0).placements.is_empty());
}
