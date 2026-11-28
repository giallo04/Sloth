//! Esportazione 3MF (M-41a): archivio ZIP stored con `3D/3dmodel.model`.
//! Il colore per triangolo (`Mesh::regions`, `0xRRGGBBAA`) diventa una `basematerials`
//! con i valori distinti in ordine crescente; i triangoli senza colore (regione 0)
//! non hanno `pid`. Una mesh senza colore non produce `basematerials`.

use crate::zip::write_zip_stored;
use forma_kernel::Mesh;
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

/// Contenuto di `3D/3dmodel.model`.
pub fn model_xml(mesh: &Mesh, part_name: &str) -> String {
    let mut palette: BTreeMap<u32, usize> = BTreeMap::new();
    for i in 0..mesh.triangles.len() {
        let r = mesh.region_of(i);
        if r != 0 {
            palette.insert(r, 0);
        }
    }
    for (i, (_, idx)) in palette.iter_mut().enumerate() {
        *idx = i;
    }

    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str("<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n");
    let _ = writeln!(
        s,
        " <metadata name=\"Title\">{}</metadata>",
        xml_escape(part_name)
    );
    s.push_str(" <resources>\n");
    if !palette.is_empty() {
        s.push_str("  <basematerials id=\"1\">\n");
        for (i, (rgba, _)) in palette.iter().enumerate() {
            let _ = writeln!(
                s,
                "   <base name=\"color_{i}\" displaycolor=\"#{rgba:08X}\"/>"
            );
        }
        s.push_str("  </basematerials>\n");
    }
    s.push_str("  <object id=\"2\" type=\"model\">\n   <mesh>\n    <vertices>\n");
    for v in &mesh.vertices {
        let _ = writeln!(
            s,
            "     <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>",
            num(v.x),
            num(v.y),
            num(v.z)
        );
    }
    s.push_str("    </vertices>\n    <triangles>\n");
    for (i, t) in mesh.triangles.iter().enumerate() {
        let r = mesh.region_of(i);
        if r == 0 {
            let _ = writeln!(
                s,
                "     <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>",
                t[0], t[1], t[2]
            );
        } else {
            let p = palette[&r];
            let _ = writeln!(
                s,
                "     <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\" pid=\"1\" p1=\"{p}\"/>",
                t[0], t[1], t[2]
            );
        }
    }
    s.push_str("    </triangles>\n   </mesh>\n  </object>\n </resources>\n");
    s.push_str(" <build>\n  <item objectid=\"2\"/>\n </build>\n</model>\n");
    s
}

/// Archivio 3MF completo (byte deterministici).
pub fn encode_3mf(mesh: &Mesh, part_name: &str) -> Vec<u8> {
    let model = model_xml(mesh, part_name);
    write_zip_stored(&[
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", RELS.as_bytes()),
        ("3D/3dmodel.model", model.as_bytes()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use forma_kernel::Vec3;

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
    fn negative_zero_is_normalized() {
        assert_eq!(num(-0.0), "0");
        assert_eq!(num(1.5), "1.5");
    }
}
