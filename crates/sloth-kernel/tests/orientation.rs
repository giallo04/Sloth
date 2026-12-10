// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_kernel::{Mesh, Vec3, build_polyhedron_mesh};

fn tetra() -> Mesh {
    let v = vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
    ];
    Mesh::new(v, vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]])
}

#[test]
fn outward_mesh_is_valid_solid() {
    let m = tetra();
    assert!((m.signed_volume_mm3() - 1.0 / 6.0).abs() < 1e-12);
    assert!(m.check_manifold().is_valid_solid());
}

#[test]
fn flipped_mesh_is_closed_but_not_valid_solid() {
    let mut m = tetra();
    for t in &mut m.triangles {
        t.swap(1, 2);
    }
    let chk = m.check_manifold();
    assert!(chk.is_closed_manifold);
    assert!(!chk.is_outward_oriented);
    assert!(!chk.is_valid_solid());
    assert!(m.signed_volume_mm3() < 0.0);
    assert!((m.volume_mm3() - 1.0 / 6.0).abs() < 1e-12);
}

#[test]
fn build_polyhedron_flips_inverted_input() {
    let verts = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let tris = [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]];
    let m = build_polyhedron_mesh(&verts, &tris).unwrap();
    assert!(m.signed_volume_mm3() > 0.0);
}
