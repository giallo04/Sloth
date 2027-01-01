// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Esportazione glTF binario (GLB 2.0, M-41/M-43).
//!
//! Una `mesh` per parte, una `primitive` per regione colore (le regioni senza colore usano il
//! materiale "default"). Materiali PBR: `baseColorFactor` lineare, `metallicFactor` 0,
//! `roughnessFactor` 0.8, nome in `materials[].name`. Coordinate: Sloth e' Z-up in mm,
//! glTF e' Y-up in metri: `(x, y, z) -> (x, z, -y) * 0.001` (rotazione propria, il winding resta).
//! Output deterministico: JSON scritto a mano con ordine fisso, buffer little-endian.

use crate::threemf::ExportPart;
use std::collections::BTreeMap;
use std::fmt::Write as _;

fn esc(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o
}

fn f6(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn srgb_to_linear(c: u8) -> f64 {
    let x = f64::from(c) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

struct Prim {
    pos_acc: usize,
    nrm_acc: usize,
    material: usize,
}

/// Codifica una o piu' parti in un unico GLB.
pub fn encode_glb(parts: &[ExportPart<'_>]) -> Vec<u8> {
    // materiali: 0 = default (regione 0), poi uno per colore in ordine crescente
    let mut colors: BTreeMap<u32, String> = BTreeMap::new();
    for p in parts {
        for i in 0..p.mesh.triangles.len() {
            let r = p.mesh.region_of(i);
            if r != 0 {
                colors.entry(r).or_insert_with(|| {
                    p.mesh
                        .name_of_region(r)
                        .map(str::to_string)
                        .or_else(|| p.material.map(str::to_string))
                        .unwrap_or_else(|| format!("#{r:08X}"))
                });
            }
        }
    }
    let mut mat_index: BTreeMap<u32, usize> = BTreeMap::new();
    mat_index.insert(0, 0);
    for (i, r) in colors.keys().enumerate() {
        mat_index.insert(*r, i + 1);
    }

    let mut bin: Vec<u8> = Vec::new();
    let mut views = String::new();
    let mut accs = String::new();
    let mut meshes = String::new();
    let mut nodes = String::new();
    let (mut n_views, mut n_accs) = (0usize, 0usize);

    for (pi, part) in parts.iter().enumerate() {
        let m = part.mesh;
        // triangoli per materiale, in ordine di indice
        let mut by_mat: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for t in 0..m.triangles.len() {
            by_mat
                .entry(mat_index[&m.region_of(t)])
                .or_default()
                .push(t);
        }
        let mut prims: Vec<Prim> = Vec::new();
        for (mat, tris) in &by_mat {
            let mut pos: Vec<f32> = Vec::with_capacity(tris.len() * 9);
            let mut nrm: Vec<f32> = Vec::with_capacity(tris.len() * 9);
            let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
            for &t in tris {
                let tri = m.triangles[t];
                let v: Vec<[f64; 3]> = tri
                    .iter()
                    .map(|&i| {
                        let p = m.vertices[i as usize];
                        [p.x * 0.001, p.z * 0.001, -p.y * 0.001]
                    })
                    .collect();
                let e1 = [v[1][0] - v[0][0], v[1][1] - v[0][1], v[1][2] - v[0][2]];
                let e2 = [v[2][0] - v[0][0], v[2][1] - v[0][1], v[2][2] - v[0][2]];
                let mut n = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if l > 0.0 {
                    n = [n[0] / l, n[1] / l, n[2] / l];
                }
                for p in &v {
                    for k in 0..3 {
                        let f = p[k] as f32;
                        pos.push(f);
                        mn[k] = mn[k].min(f);
                        mx[k] = mx[k].max(f);
                    }
                    for &c in n.iter().take(3) {
                        nrm.push(c as f32);
                    }
                }
            }
            let mut push_view = |data: &[f32], bin: &mut Vec<u8>| -> usize {
                let off = bin.len();
                for f in data {
                    bin.extend_from_slice(&f.to_le_bytes());
                }
                let _ = write!(
                    views,
                    "{}{{\"buffer\":0,\"byteOffset\":{off},\"byteLength\":{},\"target\":34962}}",
                    if n_views > 0 { "," } else { "" },
                    data.len() * 4
                );
                n_views += 1;
                n_views - 1
            };
            let pos_view = push_view(&pos, &mut bin);
            let nrm_view = push_view(&nrm, &mut bin);
            let count = tris.len() * 3;
            let pos_acc = n_accs;
            let _ = write!(
                accs,
                "{}{{\"bufferView\":{pos_view},\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}",
                if n_accs > 0 { "," } else { "" },
                f6(f64::from(mn[0])),
                f6(f64::from(mn[1])),
                f6(f64::from(mn[2])),
                f6(f64::from(mx[0])),
                f6(f64::from(mx[1])),
                f6(f64::from(mx[2])),
            );
            n_accs += 1;
            let nrm_acc = n_accs;
            let _ = write!(
                accs,
                ",{{\"bufferView\":{nrm_view},\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\"}}"
            );
            n_accs += 1;
            prims.push(Prim {
                pos_acc,
                nrm_acc,
                material: *mat,
            });
        }
        let mut ps = String::new();
        for (k, p) in prims.iter().enumerate() {
            let _ = write!(
                ps,
                "{}{{\"attributes\":{{\"POSITION\":{},\"NORMAL\":{}}},\"material\":{},\"mode\":4}}",
                if k > 0 { "," } else { "" },
                p.pos_acc,
                p.nrm_acc,
                p.material
            );
        }
        let _ = write!(
            meshes,
            "{}{{\"name\":\"{}\",\"primitives\":[{}]}}",
            if pi > 0 { "," } else { "" },
            esc(part.name),
            ps
        );
        let _ = write!(
            nodes,
            "{}{{\"name\":\"{}\",\"mesh\":{pi}}}",
            if pi > 0 { "," } else { "" },
            esc(part.name)
        );
    }

    let mut mats = String::from(
        "{\"name\":\"default\",\"pbrMetallicRoughness\":{\"baseColorFactor\":[0.8,0.8,0.8,1],\"metallicFactor\":0,\"roughnessFactor\":0.8}}",
    );
    for (rgba, name) in &colors {
        let (r, g, b, a) = (
            (rgba >> 24) as u8,
            (rgba >> 16) as u8,
            (rgba >> 8) as u8,
            *rgba as u8,
        );
        let _ = write!(
            mats,
            ",{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},{}],\"metallicFactor\":0,\"roughnessFactor\":0.8}}{}}}",
            esc(name),
            f6(srgb_to_linear(r)),
            f6(srgb_to_linear(g)),
            f6(srgb_to_linear(b)),
            f6(f64::from(a) / 255.0),
            if a < 255 {
                ",\"alphaMode\":\"BLEND\""
            } else {
                ""
            }
        );
    }
    let scene_nodes: Vec<String> = (0..parts.len()).map(|i| i.to_string()).collect();
    let mut json = String::new();
    let _ = write!(
        json,
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"sloth\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[{}]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        scene_nodes.join(","),
        nodes,
        meshes,
        mats,
        accs,
        views,
        bin.len()
    );
    while !json.len().is_multiple_of(4) {
        json.push(' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(json.as_bytes());
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sloth_kernel::{Mesh, Vec3};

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
    fn glb_header_and_primitives_per_color() {
        let m = tetra(vec![0xFF00_00FF, 0xFF00_00FF, 0x0000_FFFF, 0]);
        let part = ExportPart {
            name: "T",
            mesh: &m,
            material: None,
        };
        let a = encode_glb(&[part]);
        let b = encode_glb(&[part]);
        assert_eq!(a, b);
        assert_eq!(&a[0..4], b"glTF");
        assert_eq!(
            u32::from_le_bytes(a[8..12].try_into().unwrap()) as usize,
            a.len()
        );
        let json = String::from_utf8_lossy(&a);
        assert_eq!(json.matches("\"mode\":4").count(), 3);
        assert!(json.contains("\"roughnessFactor\":0.8"));
        assert!(json.contains("\"metallicFactor\":0"));
    }
}
