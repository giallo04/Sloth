// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Esportazione 3MF (M-41a): archivio ZIP stored con `3D/3dmodel.model`.
//! Il colore per triangolo (`Mesh::regions`, `0xRRGGBBAA`) diventa una `basematerials`
//! con i valori distinti in ordine crescente; i triangoli senza colore (regione 0)
//! non hanno `pid`. Una mesh senza colore non produce `basematerials`.

use crate::zip::write_zip_stored;
use sloth_kernel::Mesh;
use std::collections::BTreeMap;
use std::fmt::Write as _;

const CONTENT_TYPES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>";

const RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>";

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

fn num(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    format!("{v}")
}

/// Una parte da esportare (M-41): nome, mesh e nome materiale opzionale.
/// Il nome materiale e' usato per le regioni colore senza nome proprio (`Mesh::region_names`).
#[derive(Debug, Clone, Copy)]
pub struct ExportPart<'a> {
    pub name: &'a str,
    pub mesh: &'a Mesh,
    pub material: Option<&'a str>,
}

/// Posizione di una parte sul piatto: traslazione (mm) e rotazione attorno a Z (gradi).
/// `sloth-core` la ricava da `sloth_analysis::plate::Placement` (sloth-export non dipende da analysis).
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

    let title = if parts.len() == 1 {
        parts[0].name
    } else {
        "sloth"
    };
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str("<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n");
    let _ = writeln!(
        s,
        " <metadata name=\"Title\">{}</metadata>",
        xml_escape(title)
    );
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
            let _ = write!(
                s,
                "  <object id=\"{id}\" type=\"model\">\n   <mesh>\n    <vertices>\n"
            );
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
    fn uncolored_mesh_has_no_materials() {
        let xml = model_xml(&tetra(vec![]), "A");
        assert!(!xml.contains("basematerials"));
        assert!(!xml.contains("pid="));
        assert_eq!(xml.matches("<triangle ").count(), 4);
        assert_eq!(xml.matches("<vertex ").count(), 4);
    }

    #[test]
    fn colored_mesh_has_sorted_palette_and_indices() {
        let xml = model_xml(&tetra(vec![0xFF00_00FF, 0x0000_FFFF, 0xFF00_00FF, 0]), "A");
        assert_eq!(xml.matches("<base ").count(), 2);
        let blue = xml.find("#0000FFFF").unwrap();
        let red = xml.find("#FF0000FF").unwrap();
        assert!(blue < red, "palette ordinata per valore crescente");
        // triangolo 0 rosso -> indice 1; triangolo 1 blu -> indice 0
        assert!(xml.contains("v1=\"0\" v2=\"2\" v3=\"1\" pid=\"1\" p1=\"1\""));
        assert!(xml.contains("v1=\"0\" v2=\"1\" v3=\"3\" pid=\"1\" p1=\"0\""));
        // triangolo 3 senza colore
        assert!(xml.contains("v1=\"2\" v2=\"0\" v3=\"3\"/>"));
    }

    #[test]
    fn archive_is_deterministic_and_has_parts() {
        let m = tetra(vec![0xFF00_00FF; 4]);
        let a = encode_3mf(&m, "A&B");
        let b = encode_3mf(&m, "A&B");
        assert_eq!(a, b);
        assert_eq!(&a[0..4], &[0x50, 0x4B, 0x03, 0x04]);
        for name in ["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"] {
            assert!(
                a.windows(name.len()).any(|w| w == name.as_bytes()),
                "{name}"
            );
        }
        assert!(String::from_utf8_lossy(&a).contains("A&amp;B"));
    }

    #[test]
    fn multi_part_has_one_object_and_item_per_part() {
        let a = tetra(vec![0xFF00_00FF; 4]);
        let b = tetra(vec![0x0000_FFFF; 4]);
        let parts = [
            ExportPart {
                name: "A",
                mesh: &a,
                material: Some("pla-red"),
            },
            ExportPart {
                name: "B",
                mesh: &b,
                material: None,
            },
        ];
        let pl = [
            ExportPlacement {
                translate: [10.0, 0.0, 0.0],
                rot_z_deg: 0.0,
            },
            ExportPlacement {
                translate: [0.0, 20.0, 0.0],
                rot_z_deg: 90.0,
            },
        ];
        let xml = model_xml_multi(&parts, Some(&pl));
        assert_eq!(xml.matches("<object ").count(), 2);
        assert_eq!(xml.matches("<item ").count(), 2);
        assert_eq!(xml.matches("basematerials").count(), 2); // apertura + chiusura
        assert!(xml.contains("name=\"pla-red\""));
        assert_eq!(
            encode_3mf_multi(&parts, Some(&pl)),
            encode_3mf_multi(&parts, Some(&pl))
        );
    }

    #[test]
    fn negative_zero_is_normalized() {
        assert_eq!(num(-0.0), "0");
        assert_eq!(num(1.5), "1.5");
    }
}
