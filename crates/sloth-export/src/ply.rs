// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Esportazione PLY ASCII (M-41c1). Il colore per triangolo (`Mesh::regions`,
//! `0xRRGGBBAA`) diventa il colore della faccia (`red green blue alpha`). Una mesh
//! senza colore non ha le proprieta' di colore; in una mesh parzialmente colorata i
//! triangoli senza colore sono grigio 204 204 204 255.

use sloth_kernel::Mesh;
use std::fmt::Write as _;

fn num(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    format!("{v}")
}

pub fn encode_ply(mesh: &Mesh, part_name: &str) -> Vec<u8> {
    let colored = (0..mesh.triangles.len()).any(|i| mesh.region_of(i) != 0);
    let comment: String = part_name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();

    let mut s = String::new();
    s.push_str("ply\nformat ascii 1.0\n");
    let _ = writeln!(s, "comment Sloth {comment}");
    let _ = writeln!(s, "element vertex {}", mesh.vertices.len());
    s.push_str("property float x\nproperty float y\nproperty float z\n");
    let _ = writeln!(s, "element face {}", mesh.triangles.len());
    s.push_str("property list uchar int vertex_indices\n");
    if colored {
        s.push_str(
            "property uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar alpha\n",
        );
    }
    s.push_str("end_header\n");
    for v in &mesh.vertices {
        let _ = writeln!(s, "{} {} {}", num(v.x), num(v.y), num(v.z));
    }
    for (i, t) in mesh.triangles.iter().enumerate() {
        if colored {
            let r = mesh.region_of(i);
            let (r8, g8, b8, a8) = if r == 0 {
                (204, 204, 204, 255)
            } else {
                (
                    (r >> 24) & 0xFF,
                    (r >> 16) & 0xFF,
                    (r >> 8) & 0xFF,
                    r & 0xFF,
                )
            };
            let _ = writeln!(s, "3 {} {} {} {r8} {g8} {b8} {a8}", t[0], t[1], t[2]);
        } else {
            let _ = writeln!(s, "3 {} {} {}", t[0], t[1], t[2]);
        }
    }
    s.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sloth_kernel::Vec3;

    fn tetra(regions: Vec<u32>) -> Mesh {
        let mut m = Mesh::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]],
        );
        m.regions = regions;
        m
    }

    #[test]
    fn uncolored_mesh_has_no_color_properties() {
        let t = String::from_utf8(encode_ply(&tetra(vec![]), "A")).unwrap();
        assert!(t.starts_with("ply\nformat ascii 1.0\n"));
        assert!(!t.contains("property uchar red"));
        assert!(t.contains("element vertex 4\n"));
        assert!(t.contains("element face 4\n"));
        assert!(t.contains("\n3 0 2 1\n"));
    }

    #[test]
    fn colored_mesh_has_face_colors_and_gray_default() {
        let t = String::from_utf8(encode_ply(
            &tetra(vec![0xFF00_00FF, 0x0000_FF80, 0xFF00_00FF, 0]),
            "A",
        ))
        .unwrap();
        assert!(t.contains("property uchar alpha\nend_header\n"));
        assert!(t.contains("\n3 0 2 1 255 0 0 255\n"));
        assert!(t.contains("\n3 0 1 3 0 0 255 128\n"));
        assert!(t.contains("\n3 2 0 3 204 204 204 255\n"));
    }

    #[test]
    fn output_is_deterministic() {
        let m = tetra(vec![0xFF00_00FF, 0, 0x0000_FFFF, 0]);
        assert_eq!(encode_ply(&m, "A"), encode_ply(&m, "A"));
    }
}
