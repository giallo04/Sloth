// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_kernel::shape2::Region;
use sloth_kernel::sweep::revolve_region;

fn signed_volume(m: &sloth_kernel::Mesh) -> f64 {
    let mut v6 = 0.0;
    for t in &m.triangles {
        let (a, b, c) = (
            m.vertices[t[0] as usize],
            m.vertices[t[1] as usize],
            m.vertices[t[2] as usize],
        );
        v6 += a.dot(b.cross(c));
    }
    v6 / 6.0
}

#[test]
fn revolve_is_outward_oriented() {
    let pts = vec![[0.0, 0.0], [5.0, 0.0], [5.0, 10.0], [0.0, 10.0]];
    let reg = Region::polygon(&pts, &[]).unwrap();
    for (angle, segs) in [(std::f64::consts::TAU, 64), (std::f64::consts::PI, 64)] {
        let m = revolve_region(&reg, angle, segs).unwrap();
        assert!(
            signed_volume(&m) > 0.0,
            "volume con segno negativo: solido capovolto"
        );
    }
}

#[test]
fn revolve_bottom_disc_faces_down() {
    let pts = vec![[0.0, 0.0], [5.0, 0.0], [5.0, 10.0], [0.0, 10.0]];
    let reg = Region::polygon(&pts, &[]).unwrap();
    let m = revolve_region(&reg, std::f64::consts::TAU, 64).unwrap();
    for t in &m.triangles {
        let (a, b, c) = (
            m.vertices[t[0] as usize],
            m.vertices[t[1] as usize],
            m.vertices[t[2] as usize],
        );
        if a.z == 0.0 && b.z == 0.0 && c.z == 0.0 {
            let cz = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            assert!(cz < 0.0, "normale del fondo verso +Z");
        }
    }
}
