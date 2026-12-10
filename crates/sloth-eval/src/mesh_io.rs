// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Lettura di mesh STL (binario e ASCII) e OBJ per il builtin `mesh` (M-26).
//!
//! Il modulo e' puro: lavora su byte e non tocca il file system. Il risultato e' deterministico:
//! i vertici sono saldati per uguaglianza esatta dei bit (con `-0.0` normalizzato a `+0.0`) e
//! numerati in ordine di prima comparsa. I codici di errore sono `E5321`-`E5323`; `E5320`
//! (file illeggibile) e' emesso dal chiamante.

use std::collections::HashMap;

/// Mesh grezza in unita' del file: vertici saldati e triangoli indicizzati.
#[derive(Debug, Clone, PartialEq)]
pub struct RawMesh {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// Triangoli scartati perche' degeneri dopo il weld (due o tre vertici coincidenti).
    // Letto solo dai test: il builtin non ha ancora un canale per gli avvisi.
    #[allow(dead_code)]
    pub dropped_degenerate: usize,
}

/// Errore di lettura: `code` e' il codice del catalogo, `message` il testo senza prefisso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeshError {
    pub code: &'static str,
    pub message: String,
}

impl MeshError {
    /// Sloth `"E5322: testo"` attesa da `split_error_code` in `sloth-eval`.
    pub fn to_prefixed(&self) -> String {
        format!("{}: {}", self.code, self.message)
    }
}

fn err<T>(code: &'static str, message: impl Into<String>) -> Result<T, MeshError> {
    Err(MeshError {
        code,
        message: message.into(),
    })
}

/// Fattore moltiplicativo verso i millimetri per un'unita' ammessa (`mm`, `um`, `cm`, `m`, `inch`).
pub fn unit_factor(unit: &str) -> Option<f64> {
    match unit {
        "mm" => Some(1.0),
        "um" => Some(0.001),
        "cm" => Some(10.0),
        "m" => Some(1000.0),
        "inch" => Some(25.4),
        _ => None,
    }
}

/// Legge una mesh riconoscendo il formato dal contenuto (non dall'estensione).
/// `max_triangles` limita i triangoli del file prima di allocare.
pub fn parse_mesh(bytes: &[u8], max_triangles: usize) -> Result<RawMesh, MeshError> {
    if let Some(count) = binary_stl_count(bytes) {
        return parse_binary_stl(bytes, count, max_triangles);
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return err(
            "E5321",
            "unrecognized mesh format: expected binary STL, ASCII STL or OBJ",
        );
    };
    let trimmed = text.trim_start();
    if trimmed.starts_with("solid") && trimmed.contains("facet") {
        return parse_ascii_stl(text, max_triangles);
    }
    if text.lines().any(|l| {
        let l = l.trim_start();
        l.starts_with("v ") || l.starts_with("f ")
    }) {
        return parse_obj(text, max_triangles);
    }
    err(
        "E5321",
        "unrecognized mesh format: expected binary STL, ASCII STL or OBJ",
    )
}

// ------------------------------------------------------------------ costruttore comune

struct Builder {
    vertices: Vec<[f64; 3]>,
    weld: HashMap<[u64; 3], u32>,
    triangles: Vec<[u32; 3]>,
    dropped: usize,
    max_triangles: usize,
}

impl Builder {
    fn new(max_triangles: usize) -> Self {
        Self {
            vertices: Vec::new(),
            weld: HashMap::new(),
            triangles: Vec::new(),
            dropped: 0,
            max_triangles,
        }
    }

    fn vertex(&mut self, p: [f64; 3]) -> Result<u32, MeshError> {
        if !p.iter().all(|c| c.is_finite()) {
            return err("E5322", "mesh vertex coordinates must be finite");
        }
        // `+ 0.0` trasforma -0.0 in +0.0, cosi' le due forme si saldano.
        let key = [
            (p[0] + 0.0).to_bits(),
            (p[1] + 0.0).to_bits(),
            (p[2] + 0.0).to_bits(),
        ];
        if let Some(&i) = self.weld.get(&key) {
            return Ok(i);
        }
        let Ok(i) = u32::try_from(self.vertices.len()) else {
            return err("E5323", "mesh has too many vertices");
        };
        self.vertices.push([p[0] + 0.0, p[1] + 0.0, p[2] + 0.0]);
        self.weld.insert(key, i);
        Ok(i)
    }

    fn triangle(&mut self, a: u32, b: u32, c: u32) -> Result<(), MeshError> {
        if a == b || b == c || c == a {
            self.dropped += 1;
            return Ok(());
        }
        if self.triangles.len() >= self.max_triangles {
            return err(
                "E5323",
                format!("mesh exceeds the limit of {} triangles", self.max_triangles),
            );
        }
        self.triangles.push([a, b, c]);
        Ok(())
    }

    fn finish(self) -> Result<RawMesh, MeshError> {
        if self.triangles.is_empty() {
            return err("E5322", "mesh contains no valid triangles");
        }
        Ok(RawMesh {
            vertices: self.vertices,
            triangles: self.triangles,
            dropped_degenerate: self.dropped,
        })
    }
}

// ------------------------------------------------------------------ STL binario

/// `Some(n)` se la lunghezza coincide esattamente con `84 + 50 * n` (anche se l'intestazione
/// comincia con "solid", come fanno vari esportatori).
fn binary_stl_count(bytes: &[u8]) -> Option<u32> {
    let head: [u8; 4] = bytes.get(80..84)?.try_into().ok()?;
    let n = u32::from_le_bytes(head);
    let expected = 84u64 + 50u64 * u64::from(n);
    (n > 0 && bytes.len() as u64 == expected).then_some(n)
}

fn read_f32(bytes: &[u8], at: usize) -> f64 {
    let raw: [u8; 4] = [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
    f64::from(f32::from_le_bytes(raw))
}

fn parse_binary_stl(bytes: &[u8], count: u32, max: usize) -> Result<RawMesh, MeshError> {
    if count as usize > max {
        return err(
            "E5323",
            format!("mesh has {count} triangles, the limit is {max}"),
        );
    }
    let mut b = Builder::new(max);
    for i in 0..count as usize {
        let base = 84 + 50 * i + 12; // salta la normale
        let mut idx = [0u32; 3];
        for (k, slot) in idx.iter_mut().enumerate() {
            let o = base + 12 * k;
            *slot = b.vertex([
                read_f32(bytes, o),
                read_f32(bytes, o + 4),
                read_f32(bytes, o + 8),
            ])?;
        }
        b.triangle(idx[0], idx[1], idx[2])?;
    }
    b.finish()
}

// ------------------------------------------------------------------ STL ASCII

fn parse_f64(tok: Option<&str>, what: &str) -> Result<f64, MeshError> {
    match tok.and_then(|t| t.parse::<f64>().ok()) {
        Some(v) => Ok(v),
        None => err("E5322", format!("invalid number in {what}")),
    }
}

fn parse_ascii_stl(text: &str, max: usize) -> Result<RawMesh, MeshError> {
    let mut b = Builder::new(max);
    let mut pending: Vec<u32> = Vec::with_capacity(3);
    let mut tokens = text.split_whitespace();
    while let Some(tok) = tokens.next() {
        if !tok.eq_ignore_ascii_case("vertex") {
            continue;
        }
        let x = parse_f64(tokens.next(), "STL vertex")?;
        let y = parse_f64(tokens.next(), "STL vertex")?;
        let z = parse_f64(tokens.next(), "STL vertex")?;
        pending.push(b.vertex([x, y, z])?);
        if pending.len() == 3 {
            b.triangle(pending[0], pending[1], pending[2])?;
            pending.clear();
        }
    }
    if !pending.is_empty() {
        return err("E5322", "STL facet with fewer than 3 vertices");
    }
    b.finish()
}

// ------------------------------------------------------------------ OBJ

fn obj_index(tok: &str, count: usize) -> Result<usize, MeshError> {
    let head = tok.split('/').next().unwrap_or("");
    let Ok(raw) = head.parse::<i64>() else {
        return err("E5322", format!("invalid OBJ face index `{tok}`"));
    };
    let n = count as i64;
    let idx = if raw > 0 { raw - 1 } else { n + raw };
    if raw == 0 || idx < 0 || idx >= n {
        return err(
            "E5322",
            format!("OBJ face index {raw} out of range (1..{n})"),
        );
    }
    Ok(idx as usize)
}

fn parse_obj(text: &str, max: usize) -> Result<RawMesh, MeshError> {
    let mut b = Builder::new(max);
    let mut raw: Vec<[f64; 3]> = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let x = parse_f64(it.next(), "OBJ vertex")?;
                let y = parse_f64(it.next(), "OBJ vertex")?;
                let z = parse_f64(it.next(), "OBJ vertex")?;
                raw.push([x, y, z]);
            }
            Some("f") => {
                let mut ids = Vec::new();
                for tok in it {
                    let i = obj_index(tok, raw.len())?;
                    ids.push(b.vertex(raw[i])?);
                }
                if ids.len() < 3 {
                    return err("E5322", "OBJ face with fewer than 3 vertices");
                }
                for k in 1..ids.len() - 1 {
                    b.triangle(ids[0], ids[k], ids[k + 1])?;
                }
            }
            _ => {}
        }
    }
    b.finish()
}

/// Numero di spigoli orientati senza il gemello opposto (0 = chiusa e coerente).
pub fn open_edge_count(mesh: &RawMesh) -> usize {
    let mut count: HashMap<(u32, u32), u32> = HashMap::new();
    for t in &mesh.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *count.entry((a, b)).or_insert(0) += 1;
        }
    }
    count
        .iter()
        .filter(|&(&(a, b), &n)| n != 1 || count.get(&(b, a)) != Some(&1))
        .count()
}

#[cfg(test)]
mod closure_tests {
    use super::*;

    const TET_OBJ: &str = "v 0 0 0\nv 0 1 0\nv 1 0 0\nv 0 0 1\n\
                           f 1 2 3\nf 1 3 4\nf 1 4 2\nf 3 2 4\n";

    #[test]
    fn closed_tetrahedron_has_no_open_edges() {
        let m = parse_mesh(TET_OBJ.as_bytes(), 100).unwrap();
        assert_eq!(open_edge_count(&m), 0);
    }

    #[test]
    fn missing_face_leaves_open_edges() {
        let txt = "v 0 0 0\nv 0 1 0\nv 1 0 0\nv 0 0 1\nf 1 2 3\nf 1 3 4\nf 1 4 2\n";
        let m = parse_mesh(txt.as_bytes(), 100).unwrap();
        assert!(open_edge_count(&m) > 0);
    }

    #[test]
    fn inconsistent_winding_is_reported() {
        let txt = "v 0 0 0\nv 0 1 0\nv 1 0 0\nv 0 0 1\nf 1 2 3\nf 1 3 4\nf 1 2 4\nf 3 2 4\n";
        let m = parse_mesh(txt.as_bytes(), 100).unwrap();
        assert!(open_edge_count(&m) > 0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    const BIG: usize = 1_000_000;

    fn binary_stl(tris: &[[[f32; 3]; 3]]) -> Vec<u8> {
        let mut out = vec![0u8; 80];
        out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
        for t in tris {
            out.extend_from_slice(&[0u8; 12]);
            for v in t {
                for c in v {
                    out.extend_from_slice(&c.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0u8; 2]);
        }
        out
    }

    const TET: [[[f32; 3]; 3]; 4] = [
        [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    ];

    #[test]
    fn binary_stl_is_welded() {
        let m = parse_mesh(&binary_stl(&TET), BIG).unwrap();
        assert_eq!(m.vertices.len(), 4);
        assert_eq!(m.triangles.len(), 4);
        assert_eq!(m.dropped_degenerate, 0);
        assert_eq!(m.vertices[0], [0.0, 0.0, 0.0]);
    }

    #[test]
    fn binary_stl_with_solid_header_is_still_binary() {
        let mut bytes = binary_stl(&TET);
        bytes[..5].copy_from_slice(b"solid");
        assert_eq!(parse_mesh(&bytes, BIG).unwrap().triangles.len(), 4);
    }

    #[test]
    fn ascii_stl_matches_binary() {
        let txt = "solid t\nfacet normal 0 0 0\nouter loop\nvertex 0 0 0\nvertex 0 1 0\n\
                   vertex 1 0 0\nendloop\nendfacet\nendsolid t\n";
        let m = parse_mesh(txt.as_bytes(), BIG).unwrap();
        assert_eq!(m.triangles, vec![[0, 1, 2]]);
        assert_eq!(m.vertices[2], [1.0, 0.0, 0.0]);
    }

    #[test]
    fn obj_quad_is_fan_triangulated_with_negative_indices() {
        let txt = "# quad\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1/1/1 2 3 4\nf -4 -3 -2\n";
        let m = parse_mesh(txt.as_bytes(), BIG).unwrap();
        assert_eq!(m.triangles, vec![[0, 1, 2], [0, 2, 3], [0, 1, 2]]);
    }

    #[test]
    fn negative_zero_welds_with_positive_zero() {
        let txt = "v 0 0 0\nv -0 0 0\nv 1 0 0\nv 0 1 0\nf 1 3 4\nf 2 3 4\n";
        let m = parse_mesh(txt.as_bytes(), BIG).unwrap();
        assert_eq!(m.vertices.len(), 3);
    }

    #[test]
    fn degenerate_triangles_are_dropped_and_counted() {
        let txt = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 0\nf 1 2 3\nf 1 4 2\n";
        let m = parse_mesh(txt.as_bytes(), BIG).unwrap();
        assert_eq!(m.triangles.len(), 1);
        assert_eq!(m.dropped_degenerate, 1);
    }

    #[test]
    fn triangle_limit_is_enforced() {
        let e = parse_mesh(&binary_stl(&TET), 3).unwrap_err();
        assert_eq!(e.code, "E5323");
        let txt = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 1 1 1\nf 1 2 3\nf 2 3 4\n";
        assert_eq!(parse_mesh(txt.as_bytes(), 1).unwrap_err().code, "E5323");
    }

    #[test]
    fn unknown_and_invalid_inputs_have_codes() {
        assert_eq!(parse_mesh(b"hello", BIG).unwrap_err().code, "E5321");
        assert_eq!(
            parse_mesh(&[0xff, 0xfe, 0x00], BIG).unwrap_err().code,
            "E5321"
        );
        assert_eq!(
            parse_mesh(b"v 0 0 0\nf 1 2 3\n", BIG).unwrap_err().code,
            "E5322"
        );
        assert_eq!(parse_mesh(b"v 0 0 x\n", BIG).unwrap_err().code, "E5322");
        assert_eq!(
            parse_mesh(b"v 0 0 0\nf 0 1 2\n", BIG).unwrap_err().code,
            "E5322"
        );
        let nan = binary_stl(&[[[f32::NAN, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]]);
        assert_eq!(parse_mesh(&nan, BIG).unwrap_err().code, "E5322");
    }

    #[test]
    fn prefixed_error_matches_split_error_code_shape() {
        let e = parse_mesh(b"hello", BIG).unwrap_err();
        assert!(e.to_prefixed().starts_with("E5321: "));
    }

    #[test]
    fn units() {
        assert_eq!(unit_factor("inch"), Some(25.4));
        assert_eq!(unit_factor("m"), Some(1000.0));
        assert_eq!(unit_factor("ft"), None);
    }
}
