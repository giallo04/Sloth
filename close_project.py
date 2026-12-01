#!/usr/bin/env python3
"""
close_project.py - applica al repo Forma i pezzi del piano di chiusura che si possono
scrivere in modo sicuro sul codice visibile nello snapshot.

Uso:   python close_project.py [RADICE_REPO] [--dry-run]

Ogni patch cerca un'ancora esatta: se manca, lo script si ferma con un errore chiaro
(niente modifiche a meta' file). Rieseguirlo e' sicuro: le patch gia' applicate
vengono riconosciute e saltate. Gestisce file con fine riga CRLF o LF.
"""
import re
import shutil
import sys
from datetime import date
from pathlib import Path

args = [a for a in sys.argv[1:] if not a.startswith("--")]
DRY = "--dry-run" in sys.argv
ROOT = Path(args[0] if args else ".").resolve()
LOG = []


def log(msg):
    LOG.append(msg)
    print(msg)


def read(p):
    raw = (ROOT / p).read_bytes().decode("utf-8")
    crlf = "\r\n" in raw
    return raw.replace("\r\n", "\n"), crlf


def write(p, text, crlf=False):
    if DRY:
        return
    path = ROOT / p
    path.parent.mkdir(parents=True, exist_ok=True)
    if crlf:
        text = text.replace("\n", "\r\n")
    path.write_bytes(text.encode("utf-8"))


def new_file(p, text):
    if (ROOT / p).exists():
        log(f"= esiste gia': {p} (non sovrascritto)")
        return
    write(p, text)
    log(f"+ creato {p}")


def edit(p, old, new, marker=None, count=1):
    """Sostituisce `old` con `new`. `marker`: testo che, se gia' presente, indica patch applicata."""
    text, crlf = read(p)
    if marker and marker in text:
        log(f"= gia' applicato: {p} [{marker[:40]}]")
        return
    if old not in text:
        sys.exit(f"ERRORE: ancora non trovata in {p}:\n---\n{old[:300]}\n---")
    write(p, text.replace(old, new, count), crlf)
    log(f"~ modificato {p}")


def edit_between(p, start, end, new, marker):
    text, crlf = read(p)
    if marker in text:
        log(f"= gia' applicato: {p} [{marker[:40]}]")
        return
    i = text.find(start)
    j = text.find(end, i + 1) if i >= 0 else -1
    if i < 0 or j < 0:
        sys.exit(f"ERRORE: intervallo non trovato in {p}: {start[:60]!r} .. {end[:60]!r}")
    write(p, text[:i] + new + text[j:], crlf)
    log(f"~ modificato {p} (intervallo)")


def append_once(p, text_add, marker):
    text, crlf = read(p)
    if marker in text:
        log(f"= gia' applicato: {p} [{marker[:40]}]")
        return
    if not text.endswith("\n"):
        text += "\n"
    write(p, text + text_add, crlf)
    log(f"~ aggiunto in coda a {p}")


# ---------------------------------------------------------------------------
# 0. Pulizia repo
# ---------------------------------------------------------------------------
def step0():
    for f in [
        "crates/forma-cli/src/main.rs.bak",
        "crates/forma-core/src/lib.rs.bak",
        "crates/forma-kernel/Cargo.toml.bak",
        "crates/forma-kernel/src/field.rs.bak",
        "crates/forma-kernel-manifold/src/lib.rs.bak",
        "docs/STATUS.md.bak",
        "step.py",
        "patch.ps1",
        "struttura.txt",
    ]:
        p = ROOT / f
        if p.exists():
            if not DRY:
                p.unlink()
            log(f"- eliminato {f}")
    for d in ["__pycache__", "out"]:
        p = ROOT / d
        if p.is_dir():
            if not DRY:
                shutil.rmtree(p)
            log(f"- eliminata cartella {d}/")
    gi = ROOT / ".gitignore"
    cur = gi.read_text(encoding="utf-8") if gi.exists() else ""
    have = {l.strip() for l in cur.splitlines()}
    add = [x for x in ["out/", "__pycache__/", "*.bak"] if x not in have]
    if add:
        if not DRY:
            gi.write_text(cur + ("" if cur.endswith("\n") or not cur else "\n") + "\n".join(add) + "\n", encoding="utf-8")
        log(f"~ .gitignore: aggiunti {add}")


# ---------------------------------------------------------------------------
# 4a. 3MF multi-oggetto
# ---------------------------------------------------------------------------
THREEMF_NEW = r'''/// Una parte da esportare (M-41): nome, mesh e nome materiale opzionale.
/// Il nome materiale e' usato per le regioni colore senza nome proprio (`Mesh::region_names`).
#[derive(Debug, Clone, Copy)]
pub struct ExportPart<'a> {
    pub name: &'a str,
    pub mesh: &'a Mesh,
    pub material: Option<&'a str>,
}

/// Posizione di una parte sul piatto: traslazione (mm) e rotazione attorno a Z (gradi).
/// `forma-core` la ricava da `forma_analysis::plate::Placement` (forma-export non dipende da analysis).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ExportPlacement {
    pub translate: [f64; 3],
    pub rot_z_deg: f64,
}

fn material_name(part: &ExportPart<'_>, rgba: u32, fallback_idx: usize) -> String {
    if let Some(n) = part.mesh.name_of_region(rgba) {
        return n.to_string();
    }
    if let Some(m) = part.material {
        return m.to_string();
    }
    format!("color_{fallback_idx}")
}

/// Contenuto di `3D/3dmodel.model` per una o piu' parti: un `<object>` per parte
/// (id 2, 3, ...), un'unica `basematerials` (id 1) con i colori distinti in ordine crescente,
/// un `<item>` in `<build>` per parte (con `transform` se c'e' un posizionamento).
pub fn model_xml_multi(parts: &[ExportPart<'_>], plate: Option<&[ExportPlacement]>) -> String {
    let mut palette: BTreeMap<u32, (usize, String)> = BTreeMap::new();
    for part in parts {
        for i in 0..part.mesh.triangles.len() {
            let r = part.mesh.region_of(i);
            if r != 0 && !palette.contains_key(&r) {
                palette.insert(r, (0, String::new()));
            }
        }
    }
    for (i, (rgba, (idx, name))) in palette.iter_mut().enumerate() {
        *idx = i;
        // il primo nome trovato (ordine delle parti) vince: deterministico
        *name = parts
            .iter()
            .find(|p| (0..p.mesh.triangles.len()).any(|t| p.mesh.region_of(t) == *rgba))
            .map(|p| material_name(p, *rgba, i))
            .unwrap_or_else(|| format!("color_{i}"));
    }

    let title = if parts.len() == 1 { parts[0].name } else { "forma" };
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str("<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n");
    let _ = writeln!(s, " <metadata name=\"Title\">{}</metadata>", xml_escape(title));
    s.push_str(" <resources>\n");
    if !palette.is_empty() {
        s.push_str("  <basematerials id=\"1\">\n");
        for (rgba, (_, name)) in palette.iter() {
            let _ = writeln!(
                s,
                "   <base name=\"{}\" displaycolor=\"#{rgba:08X}\"/>",
                xml_escape(name)
            );
        }
        s.push_str("  </basematerials>\n");
    }
    for (k, part) in parts.iter().enumerate() {
        let id = k + 2;
        if parts.len() == 1 {
            let _ = write!(s, "  <object id=\"{id}\" type=\"model\">\n   <mesh>\n    <vertices>\n");
        } else {
            let _ = write!(
                s,
                "  <object id=\"{id}\" type=\"model\" name=\"{}\">\n   <mesh>\n    <vertices>\n",
                xml_escape(part.name)
            );
        }
        for v in &part.mesh.vertices {
            let _ = writeln!(
                s,
                "     <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>",
                num(v.x),
                num(v.y),
                num(v.z)
            );
        }
        s.push_str("    </vertices>\n    <triangles>\n");
        for (i, t) in part.mesh.triangles.iter().enumerate() {
            let r = part.mesh.region_of(i);
            if r == 0 {
                let _ = writeln!(
                    s,
                    "     <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>",
                    t[0], t[1], t[2]
                );
            } else {
                let p = palette[&r].0;
                let _ = writeln!(
                    s,
                    "     <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\" pid=\"1\" p1=\"{p}\"/>",
                    t[0], t[1], t[2]
                );
            }
        }
        s.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    s.push_str(" </resources>\n <build>\n");
    for k in 0..parts.len() {
        let id = k + 2;
        match plate.and_then(|p| p.get(k)) {
            Some(pl) => {
                let (sn, cs) = pl.rot_z_deg.to_radians().sin_cos();
                let _ = writeln!(
                    s,
                    "  <item objectid=\"{id}\" transform=\"{} {} 0 {} {} 0 0 0 1 {} {} {}\"/>",
                    num(cs),
                    num(sn),
                    num(-sn),
                    num(cs),
                    num(pl.translate[0]),
                    num(pl.translate[1]),
                    num(pl.translate[2])
                );
            }
            None => {
                let _ = writeln!(s, "  <item objectid=\"{id}\"/>");
            }
        }
    }
    s.push_str(" </build>\n</model>\n");
    s
}

/// Contenuto di `3D/3dmodel.model` per una sola parte.
pub fn model_xml(mesh: &Mesh, part_name: &str) -> String {
    model_xml_multi(
        &[ExportPart {
            name: part_name,
            mesh,
            material: None,
        }],
        None,
    )
}

/// Archivio 3MF con piu' parti e posizionamento opzionale sul piatto (byte deterministici).
pub fn encode_3mf_multi(parts: &[ExportPart<'_>], plate: Option<&[ExportPlacement]>) -> Vec<u8> {
    let model = model_xml_multi(parts, plate);
    write_zip_stored(&[
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", RELS.as_bytes()),
        ("3D/3dmodel.model", model.as_bytes()),
    ])
}

/// Archivio 3MF completo di una sola parte (wrapper di [`encode_3mf_multi`]).
pub fn encode_3mf(mesh: &Mesh, part_name: &str) -> Vec<u8> {
    encode_3mf_multi(
        &[ExportPart {
            name: part_name,
            mesh,
            material: None,
        }],
        None,
    )
}

'''

THREEMF_TESTS = r'''
    #[test]
    fn multi_part_has_one_object_and_item_per_part() {
        let a = tetra(vec![0xFF00_00FF; 4]);
        let b = tetra(vec![0x0000_FFFF; 4]);
        let parts = [
            ExportPart { name: "A", mesh: &a, material: Some("pla-red") },
            ExportPart { name: "B", mesh: &b, material: None },
        ];
        let pl = [
            ExportPlacement { translate: [10.0, 0.0, 0.0], rot_z_deg: 0.0 },
            ExportPlacement { translate: [0.0, 20.0, 0.0], rot_z_deg: 90.0 },
        ];
        let xml = model_xml_multi(&parts, Some(&pl));
        assert_eq!(xml.matches("<object ").count(), 2);
        assert_eq!(xml.matches("<item ").count(), 2);
        assert_eq!(xml.matches("<basematerials").count(), 2); // apertura + chiusura
        assert!(xml.contains("name=\"pla-red\""));
        assert_eq!(encode_3mf_multi(&parts, Some(&pl)), encode_3mf_multi(&parts, Some(&pl)));
    }
'''


def step4_export():
    edit_between(
        "crates/forma-export/src/threemf.rs",
        "/// Contenuto di `3D/3dmodel.model`.",
        "#[cfg(test)]",
        THREEMF_NEW,
        "pub fn encode_3mf_multi",
    )
    edit(
        "crates/forma-export/src/threemf.rs",
        "    #[test]\n    fn negative_zero_is_normalized() {",
        THREEMF_TESTS.lstrip("\n") + "\n    #[test]\n    fn negative_zero_is_normalized() {",
        marker="multi_part_has_one_object_and_item_per_part",
    )
    edit(
        "crates/forma-export/src/lib.rs",
        "pub mod obj;\n",
        "pub mod font;\npub mod gltf;\npub mod obj;\n",
        marker="pub mod gltf;",
    )
    edit(
        "crates/forma-export/src/lib.rs",
        "pub use threemf::encode_3mf;\n",
        "pub use gltf::encode_glb;\npub use threemf::{ExportPart, ExportPlacement, encode_3mf, encode_3mf_multi};\n",
        marker="pub use gltf::encode_glb;",
    )
    new_file("crates/forma-export/src/gltf.rs", GLTF_RS)
    new_file("crates/forma-export/src/font.rs", build_font_rs())


GLTF_RS = r'''//! Esportazione glTF binario (GLB 2.0, M-41/M-43).
//!
//! Una `mesh` per parte, una `primitive` per regione colore (le regioni senza colore usano il
//! materiale "default"). Materiali PBR: `baseColorFactor` lineare, `metallicFactor` 0,
//! `roughnessFactor` 0.8, nome in `materials[].name`. Coordinate: Forma e' Z-up in mm,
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
    if s.is_empty() || s == "-" { "0".to_string() } else { s.to_string() }
}

fn srgb_to_linear(c: u8) -> f64 {
    let x = f64::from(c) / 255.0;
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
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
            by_mat.entry(mat_index[&m.region_of(t)]).or_default().push(t);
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
                    for k in 0..3 {
                        nrm.push(n[k] as f32);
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
                f6(f64::from(mn[0])), f6(f64::from(mn[1])), f6(f64::from(mn[2])),
                f6(f64::from(mx[0])), f6(f64::from(mx[1])), f6(f64::from(mx[2])),
            );
            n_accs += 1;
            let nrm_acc = n_accs;
            let _ = write!(
                accs,
                ",{{\"bufferView\":{nrm_view},\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\"}}"
            );
            n_accs += 1;
            prims.push(Prim { pos_acc, nrm_acc, material: *mat });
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
            if a < 255 { ",\"alphaMode\":\"BLEND\"" } else { "" }
        );
    }
    let scene_nodes: Vec<String> = (0..parts.len()).map(|i| i.to_string()).collect();
    let mut json = String::new();
    let _ = write!(
        json,
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"forma\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[{}]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        scene_nodes.join(","),
        nodes,
        meshes,
        mats,
        accs,
        views,
        bin.len()
    );
    while json.len() % 4 != 0 {
        json.push(' ');
    }
    while bin.len() % 4 != 0 {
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
    use forma_kernel::{Mesh, Vec3};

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
        let part = ExportPart { name: "T", mesh: &m, material: None };
        let a = encode_glb(&[part]);
        let b = encode_glb(&[part]);
        assert_eq!(a, b);
        assert_eq!(&a[0..4], b"glTF");
        assert_eq!(u32::from_le_bytes(a[8..12].try_into().unwrap()) as usize, a.len());
        let json = String::from_utf8_lossy(&a);
        assert_eq!(json.matches("\"mode\":4").count(), 3);
        assert!(json.contains("\"roughnessFactor\":0.8"));
        assert!(json.contains("\"metallicFactor\":0"));
    }
}
'''


FONT_ROWS = {
    "0": "01110 10001 10011 10101 11001 10001 01110",
    "1": "00100 01100 00100 00100 00100 00100 01110",
    "2": "01110 10001 00001 00010 00100 01000 11111",
    "3": "11110 00001 00001 01110 00001 00001 11110",
    "4": "00010 00110 01010 10010 11111 00010 00010",
    "5": "11111 10000 11110 00001 00001 10001 01110",
    "6": "00110 01000 10000 11110 10001 10001 01110",
    "7": "11111 00001 00010 00100 01000 01000 01000",
    "8": "01110 10001 10001 01110 10001 10001 01110",
    "9": "01110 10001 10001 01111 00001 00010 01100",
    "A": "01110 10001 10001 11111 10001 10001 10001",
    "B": "11110 10001 10001 11110 10001 10001 11110",
    "C": "01110 10001 10000 10000 10000 10001 01110",
    "D": "11110 10001 10001 10001 10001 10001 11110",
    "E": "11111 10000 10000 11110 10000 10000 11111",
    "F": "11111 10000 10000 11110 10000 10000 10000",
    "G": "01110 10001 10000 10111 10001 10001 01111",
    "H": "10001 10001 10001 11111 10001 10001 10001",
    "I": "01110 00100 00100 00100 00100 00100 01110",
    "J": "00111 00010 00010 00010 00010 10010 01100",
    "K": "10001 10010 10100 11000 10100 10010 10001",
    "L": "10000 10000 10000 10000 10000 10000 11111",
    "M": "10001 11011 10101 10101 10001 10001 10001",
    "N": "10001 11001 10101 10011 10001 10001 10001",
    "O": "01110 10001 10001 10001 10001 10001 01110",
    "P": "11110 10001 10001 11110 10000 10000 10000",
    "Q": "01110 10001 10001 10001 10101 10010 01101",
    "R": "11110 10001 10001 11110 10100 10010 10001",
    "S": "01111 10000 10000 01110 00001 00001 11110",
    "T": "11111 00100 00100 00100 00100 00100 00100",
    "U": "10001 10001 10001 10001 10001 10001 01110",
    "V": "10001 10001 10001 10001 10001 01010 00100",
    "W": "10001 10001 10001 10101 10101 11011 10001",
    "X": "10001 10001 01010 00100 01010 10001 10001",
    "Y": "10001 10001 01010 00100 00100 00100 00100",
    "Z": "11111 00001 00010 00100 01000 10000 11111",
    "#": "01010 01010 11111 01010 11111 01010 01010",
    "-": "00000 00000 00000 11111 00000 00000 00000",
    "_": "00000 00000 00000 00000 00000 00000 11111",
    ".": "00000 00000 00000 00000 00000 01100 01100",
    ":": "00000 01100 01100 00000 01100 01100 00000",
    "/": "00001 00001 00010 00100 01000 10000 10000",
    " ": "00000 00000 00000 00000 00000 00000 00000",
}


def build_font_rs():
    rows = []
    for ch, spec in FONT_ROWS.items():
        bits = ", ".join(f"0b{r}" for r in spec.split())
        c = "\\'" if ch == "'" else ch
        rows.append(f"    ('{c}', [{bits}]),")
    table = "\n".join(rows)
    return f'''//! Font bitmap 5x7 per la legenda dell'anteprima (M-55): nome, hex, id.
//! Maiuscole, cifre e `# - _ . : /`; le minuscole sono mappate sulle maiuscole.

const FONT: &[(char, [u8; 7])] = &[
{table}
];

/// Glifo 5x7: 7 righe, 5 bit ciascuna (bit 4 = colonna di sinistra). Sconosciuto -> riquadro.
pub fn glyph(c: char) -> [u8; 7] {{
    let c = c.to_ascii_uppercase();
    FONT.iter()
        .find(|(k, _)| *k == c)
        .map(|(_, g)| *g)
        .unwrap_or([0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111])
}}

/// Larghezza in pixel del testo a `scale` (6 colonne per carattere, spaziatura inclusa).
pub fn text_width(text: &str, scale: u32) -> u32 {{
    text.chars().count() as u32 * 6 * scale
}}

/// Disegna `text` con l'angolo in alto a sinistra in `(x, y)`, chiamando `put(px, py)` per ogni
/// pixel acceso. Indipendente dal formato del buffer.
pub fn draw_text(mut put: impl FnMut(i32, i32), x: i32, y: i32, text: &str, scale: u32) {{
    let s = scale.max(1) as i32;
    for (ci, ch) in text.chars().enumerate() {{
        let g = glyph(ch);
        let ox = x + ci as i32 * 6 * s;
        for (row, bits) in g.iter().enumerate() {{
            for col in 0..5 {{
                if bits & (1 << (4 - col)) != 0 {{
                    for dy in 0..s {{
                        for dx in 0..s {{
                            put(ox + col * s + dx, y + row as i32 * s + dy);
                        }}
                    }}
                }}
            }}
        }}
    }}
}}

#[cfg(test)]
mod tests {{
    use super::*;

    #[test]
    fn glyphs_cover_hex_and_names() {{
        for c in "0123456789ABCDEF#_-".chars() {{
            assert_ne!(glyph(c), [0; 7], "{{c}}");
        }}
        assert_eq!(glyph('a'), glyph('A'));
        assert_eq!(text_width("AB", 2), 24);
    }}

    #[test]
    fn draw_text_is_deterministic() {{
        let mut a = Vec::new();
        let mut b = Vec::new();
        draw_text(|x, y| a.push((x, y)), 0, 0, "A1", 1);
        draw_text(|x, y| b.push((x, y)), 0, 0, "A1", 1);
        assert_eq!(a, b);
        assert!(!a.is_empty());
    }}
}}
'''


# ---------------------------------------------------------------------------
# 4b. Report colore, DFAM max_colors
# ---------------------------------------------------------------------------
def step4_report():
    p = "crates/forma-export/src/report.rs"
    edit(
        p,
        "#[derive(Debug, Clone, Serialize)]\npub struct PartReport {",
        '''/// Statistiche per colore (regione) di una parte (M-43).
#[derive(Debug, Clone, Serialize)]
pub struct ColorStat {
    pub rgba: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub area_mm2: f64,
    pub volume_mm3: f64,
}

/// Una voce per ogni regione colore distinta (regione 0 esclusa), in ordine di `rgba`.
pub fn color_stats(mesh: &Mesh) -> Vec<ColorStat> {
    let mut ids: Vec<u32> = mesh.regions.iter().copied().filter(|&r| r != 0).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter()
        .map(|r| ColorStat {
            rgba: r,
            name: mesh.name_of_region(r).map(str::to_string),
            area_mm2: mesh.area_of_region(r),
            volume_mm3: mesh.volume_of_region(r),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct PartReport {''',
        marker="pub struct ColorStat",
    )
    edit(
        p,
        "    pub dfam: DfamReport,\n    /// Nomi dei file extra",
        "    pub dfam: DfamReport,\n    /// Area e volume per colore; omesso se la parte non ha colori.\n    #[serde(skip_serializing_if = \"Vec::is_empty\")]\n    pub colors: Vec<ColorStat>,\n    /// Nomi dei file extra",
        marker="pub colors: Vec<ColorStat>",
    )
    edit(
        p,
        "            dfam,\n            extra_files: Vec::new(),",
        "            dfam,\n            colors: color_stats(mesh),\n            extra_files: Vec::new(),",
        marker="colors: color_stats(mesh)",
    )
    text, crlf = read("crates/forma-export/src/lib.rs")
    if "ColorStat" not in text:
        text = text.replace("pub use report::{\n    BBoxReport,", "pub use report::{\n    BBoxReport, ColorStat, color_stats,", 1)
        if "ColorStat" not in text:
            sys.exit("ERRORE: blocco `pub use report::{` non riconosciuto in forma-export/src/lib.rs")
        write("crates/forma-export/src/lib.rs", text, crlf)
        log("~ modificato crates/forma-export/src/lib.rs (re-export report)")

    # analysis: colors.rs + max_colors + P0011
    new_file(
        "crates/forma-analysis/src/colors.rs",
        '''//! Conteggio dei colori di una mesh (M-43): regola DFAM `max_colors` (P0011).

use forma_kernel::Mesh;

/// Esito del conteggio.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColorsOutcome {
    /// Numero di colori distinti (regione 0 = nessun colore, esclusa).
    pub count: u32,
    /// Valori `0xRRGGBBAA` distinti, in ordine crescente.
    pub colors: Vec<u32>,
}

pub fn color_count(mesh: &Mesh) -> ColorsOutcome {
    let mut colors: Vec<u32> = mesh.regions.iter().copied().filter(|&r| r != 0).collect();
    colors.sort_unstable();
    colors.dedup();
    ColorsOutcome {
        count: colors.len() as u32,
        colors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forma_kernel::Vec3;

    #[test]
    fn counts_distinct_nonzero_regions() {
        let mut m = Mesh::new(
            vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)],
            vec![[0, 1, 2], [0, 1, 2], [0, 1, 2]],
        );
        m.regions = vec![5, 5, 0];
        assert_eq!(color_count(&m).count, 1);
        m.regions = vec![5, 7, 0];
        assert_eq!(color_count(&m).colors, vec![5, 7]);
        m.regions = vec![];
        assert_eq!(color_count(&m).count, 0);
    }
}
''',
    )
    a = "crates/forma-analysis/src/lib.rs"
    edit(a, "pub mod bvh;\n", "pub mod bvh;\npub mod colors;\n", marker="pub mod colors;")
    edit(
        a,
        "    pub bodies_single: bool,\n}",
        "    pub bodies_single: bool,\n    /// Massimo numero di colori distinti (P0011); `None` = nessun limite.\n    pub max_colors: Option<u32>,\n}",
        marker="pub max_colors: Option<u32>",
    )
    edit(
        a,
        "            bodies_single: true,\n        }",
        "            bodies_single: true,\n            max_colors: None,\n        }",
        marker="max_colors: None",
    )
    edit(
        a,
        "    findings.sort_by(|a, b| a.code.cmp(b.code));\n    DfamResult {",
        '''    // P0011 - numero di colori (cambi filamento/AMS)
    if let Some(max) = p.max_colors {
        let n = colors::color_count(mesh).count;
        if n > max {
            findings.push(Finding::new(
                "P0011",
                Level::Warning,
                format!("part uses {n} colors (limit {max})"),
                "merge similar colors or raise `max_colors`".to_string(),
                whole,
                f64::from(n),
                f64::from(max),
            ));
        }
    }

    findings.sort_by(|a, b| a.code.cmp(b.code));
    DfamResult {''',
        marker="P0011 - numero di colori",
    )
    edit(
        "crates/forma-core/src/dfam.rs",
        "(1..=10).any(|n| code == format!(\"P{n:04}\"))",
        "(1..=11).any(|n| code == format!(\"P{n:04}\"))",
        marker="(1..=11)",
    )
    edit(
        "crates/forma-core/src/dfam.rs",
        "non è `P0001`–`P0010`",
        "non è `P0001`–`P0011`",
        marker="P0001`–`P0011",
    )
    edit(
        "crates/forma-diag/src/i18n.rs",
        '"P0005", "P0006", "P0007", "P0008", "P0009", "P0010",\n    ];',
        '"P0005", "P0006", "P0007", "P0008", "P0009", "P0010", "P0011",\n    ];',
        marker='"P0010", "P0011"',
    )


# ---------------------------------------------------------------------------
# 4c. Collegamento GLB in forma-core e CLI
# ---------------------------------------------------------------------------
def step4_wiring():
    c = "crates/forma-core/src/lib.rs"
    edit(
        c,
        "    encode_3mf, encode_obj, encode_ply, encode_stl_binary,\n};",
        "    ExportPart, encode_3mf, encode_glb, encode_obj, encode_ply, encode_stl_binary,\n};",
        marker="encode_glb, encode_obj",
    )
    edit(
        c,
        "    /// Anteprima PNG (griglia 2x2 di viste), file `<Parte>.png`.\n    pub export_png: bool,\n}",
        "    /// Scrive anche `<parte>.glb` (glTF binario, un materiale PBR per colore, M-41).\n    pub export_glb: bool,\n    /// Anteprima PNG (griglia 2x2 di viste), file `<Parte>.png`.\n    pub export_png: bool,\n}",
        marker="pub export_glb: bool",
    )
    edit(
        c,
        "            if opts.export_ply {\n",
        '''            if opts.export_glb {
                extra.push(BuiltFile {
                    file_name: format!("{}.glb", art.ir.name),
                    bytes: encode_glb(&[ExportPart {
                        name: &art.ir.name,
                        mesh: &mesh,
                        material: None,
                    }]),
                });
            }
            if opts.export_ply {
''',
        marker="opts.export_glb {",
    )
    edit(
        c,
        "!(opts.export_3mf || opts.export_obj || opts.export_ply)",
        "!(opts.export_3mf || opts.export_obj || opts.export_ply || opts.export_glb)",
        marker="opts.export_ply || opts.export_glb",
    )
    m = "crates/forma-cli/src/main.rs"
    edit(m, "    let mut export_ply = false;\n", "    let mut export_ply = false;\n    let mut export_glb = false;\n", marker="let mut export_glb")
    edit(
        m,
        '                        "ply" => export_ply = true,\n                        "png" => export_png = true,\n                        other => {',
        '                        "ply" => export_ply = true,\n                        "glb" => export_glb = true,\n                        "png" => export_png = true,\n                        other => {',
        marker='"glb" => export_glb = true,\n                        "png"',
    )
    edit(
        m,
        '                "ply" => export_ply = true,\n                "png" => export_png = true,\n                _ => {}',
        '                "ply" => export_ply = true,\n                "glb" => export_glb = true,\n                "png" => export_png = true,\n                _ => {}',
        marker='"glb" => export_glb = true,\n                "png"',
    )
    edit(m, "        export_ply,\n        export_png,\n        set_overrides,", "        export_ply,\n        export_glb,\n        export_png,\n        set_overrides,", marker="export_glb,\n        export_png")
    edit(
        m,
        "(expected stl, 3mf, obj or ply)",
        "(expected stl, 3mf, obj, ply, glb or png)",
        marker="ply, glb or png",
        count=2,
    )
    text, crlf = read(m)
    if '"ply" | "glb" => list.push' not in text:
        old = '"stl" | "3mf" | "obj" | "ply" => list.push(it.to_string()),'
        if old not in text:
            sys.exit("ERRORE: parsing [export] formats non trovato in forma-cli/src/main.rs")
        write(m, text.replace(old, '"stl" | "3mf" | "obj" | "ply" | "glb" => list.push(it.to_string()),', 1), crlf)
        log("~ modificato forma-cli main.rs ([export] formats accetta glb)")


# ---------------------------------------------------------------------------
# docs/slicer-check.md, STATUS.md
# ---------------------------------------------------------------------------
def step_docs():
    new_file(
        "docs/slicer-check.md",
        """# Verifica 3MF / GLB negli slicer

Verifica **manuale** (M-41): esito da compilare dopo aver aperto i file generati da
`forma build examples/<file>.forma --export 3mf,glb`.

| Slicer | Versione | 3MF multi-oggetto | Colori per regione | Nomi materiale | Posizione sul piatto | Note |
| --- | --- | --- | --- | --- | --- | --- |
| Bambu Studio | | | | | | |
| OrcaSlicer | | | | | | |
| PrusaSlicer | | | | | | |

Controlli: (1) una parte per oggetto, separabili; (2) un filamento per colore distinto;
(3) nome materiale mostrato; (4) nessun avviso di mesh non manifold; (5) il GLB si apre in un
visualizzatore web con colori e roughness 0.8.
""",
    )


def step12_status():
    p = "docs/STATUS.md"
    text, crlf = read(p)
    today = date.today().strftime("%d/%m/%Y")
    text = re.sub(
        r"Ultimo aggiornamento: [^\n]*",
        f"Ultimo aggiornamento: {today} (applicato close_project.py: 3MF multi-oggetto, GLB, report colore, max_colors P0011, font legenda; suite completa da rieseguire)",
        text,
        count=1,
    )
    note = (
        "\n## Registro close_project.py\n\n"
        "- M-41/M-43: `encode_3mf_multi`, `encode_glb`, `--export glb`, `PartReport.colors`, DFAM `max_colors` (P0011), `docs/slicer-check.md` da compilare. Pesi heat per `pose`: FUORI SCOPE.\n"
    )
    if "Registro close_project.py" not in text:
        text = text.rstrip("\n") + "\n" + note
    write(p, text, crlf)
    log(f"~ aggiornato {p}")


def main():
    if not (ROOT / "Cargo.toml").exists():
        sys.exit(f"{ROOT} non sembra la radice del repo Forma (manca Cargo.toml)")
    step0()
    step4_export()
    step4_report()
    step4_wiring()
    step_docs()
    step12_status()
    print("\nFatto." + (" (dry-run: nessun file scritto)" if DRY else " Ora: cargo build && cargo test"))


if __name__ == "__main__":
    main()