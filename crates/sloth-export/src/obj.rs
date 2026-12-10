// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Esportazione OBJ + MTL (M-41c1).
//! Il colore per triangolo (`Mesh::regions`, `0xRRGGBBAA`) diventa un materiale `color_i`
//! (stesso ordinamento della `basematerials` del 3MF). I triangoli senza colore in una
//! mesh parzialmente colorata usano `sloth_default`. Una mesh senza colore non produce
//! ne' `mtllib` ne' MTL.

use sloth_kernel::Mesh;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// File prodotti: l'OBJ e, solo se la mesh ha colori, il relativo MTL.
pub struct ObjFiles {
    pub obj: Vec<u8>,
    pub mtl: Option<Vec<u8>>,
}

fn num(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    format!("{v}")
}

fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_whitespace() || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// `mtl_file_name` e' il nome del file MTL scritto accanto all'OBJ (es. `A.mtl`).
pub fn encode_obj(mesh: &Mesh, part_name: &str, mtl_file_name: &str) -> ObjFiles {
    let mut palette: BTreeMap<u32, usize> = BTreeMap::new();
    let mut has_plain = false;
    for i in 0..mesh.triangles.len() {
        let r = mesh.region_of(i);
        if r == 0 {
            has_plain = true;
        } else {
            palette.insert(r, 0);
        }
    }
    for (i, (_, idx)) in palette.iter_mut().enumerate() {
        *idx = i;
    }
    let colored = !palette.is_empty();

    let mut s = String::new();
    s.push_str("# Sloth OBJ\n");
    if colored {
        let _ = writeln!(s, "mtllib {}", safe(mtl_file_name));
    }
    let _ = writeln!(s, "o {}", safe(part_name));
    for v in &mesh.vertices {
        let _ = writeln!(s, "v {} {} {}", num(v.x), num(v.y), num(v.z));
    }
    let mut cur: Option<u32> = None;
    for (i, t) in mesh.triangles.iter().enumerate() {
        let r = mesh.region_of(i);
        if colored && cur != Some(r) {
            if r == 0 {
                s.push_str("usemtl sloth_default\n");
            } else {
                let _ = writeln!(s, "usemtl color_{}", palette[&r]);
            }
            cur = Some(r);
        }
        let _ = writeln!(s, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1);
    }

    let mtl = colored.then(|| {
        let mut m = String::new();
        m.push_str("# Sloth MTL\n");
        for (rgba, idx) in &palette {
            let r = f64::from((rgba >> 24) & 0xFF) / 255.0;
            let g = f64::from((rgba >> 16) & 0xFF) / 255.0;
            let b = f64::from((rgba >> 8) & 0xFF) / 255.0;
            let a = f64::from(rgba & 0xFF) / 255.0;
            let _ = writeln!(m, "newmtl color_{idx}");
            let _ = writeln!(m, "Kd {r:.6} {g:.6} {b:.6}");
            let _ = writeln!(m, "d {a:.6}");
        }
        if has_plain {
            m.push_str("newmtl sloth_default\nKd 0.800000 0.800000 0.800000\nd 1.000000\n");
        }
        m.into_bytes()
    });
    ObjFiles {
        obj: s.into_bytes(),
        mtl,
    }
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

    fn text(b: &[u8]) -> String {
        String::from_utf8(b.to_vec()).unwrap()
    }

    #[test]
    fn uncolored_mesh_has_no_mtl() {
        let f = encode_obj(&tetra(vec![]), "A", "A.mtl");
        assert!(f.mtl.is_none());
        let o = text(&f.obj);
        assert!(!o.contains("mtllib"));
        assert!(!o.contains("usemtl"));
        assert_eq!(o.matches("\nv ").count(), 4);
        assert_eq!(o.matches("\nf ").count(), 4);
        assert!(o.contains("f 1 3 2\n"));
    }

    #[test]
    fn colored_mesh_groups_materials_in_triangle_order() {
        let f = encode_obj(
            &tetra(vec![0xFF00_00FF, 0xFF00_00FF, 0x0000_FFFF, 0]),
            "A B",
            "A.mtl",
        );
        let o = text(&f.obj);
        assert!(o.contains("mtllib A.mtl\n"));
        assert!(o.contains("o A_B\n"));
        // blu (0x0000FFFF) < rosso (0xFF0000FF): blu = color_0, rosso = color_1
        let first = o.find("usemtl color_1").unwrap();
        let second = o.find("usemtl color_0").unwrap();
        let third = o.find("usemtl sloth_default").unwrap();
        assert!(first < second && second < third);
        assert_eq!(o.matches("usemtl").count(), 3);
        let m = text(&f.mtl.unwrap());
        assert!(m.contains("newmtl color_0\nKd 0.000000 0.000000 1.000000\nd 1.000000\n"));
        assert!(m.contains("newmtl color_1\nKd 1.000000 0.000000 0.000000\nd 1.000000\n"));
        assert!(m.contains("newmtl sloth_default"));
    }

    #[test]
    fn fully_colored_mesh_has_no_default_material() {
        let f = encode_obj(&tetra(vec![0xFF00_00FF; 4]), "A", "A.mtl");
        assert!(!text(&f.mtl.unwrap()).contains("sloth_default"));
        assert_eq!(text(&f.obj).matches("usemtl").count(), 1);
    }

    #[test]
    fn output_is_deterministic() {
        let m = tetra(vec![0xFF00_00FF, 0, 0x0000_FFFF, 0]);
        let a = encode_obj(&m, "A", "A.mtl");
        let b = encode_obj(&m, "A", "A.mtl");
        assert_eq!(a.obj, b.obj);
        assert_eq!(a.mtl, b.mtl);
    }
}
