// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Ispezione geometrica di una parte (M4 US-01/US-02/US-03, BR-01, BR-02).
//!
//! Tutto e' deterministico: nessun generatore casuale, nessun orologio, ordine di
//! iterazione fisso. Le funzioni lavorano su una [`Mesh`] chiusa gia' costruita.
//!
//! Soglie dei contatti (fisse, `T1`):
//! * `intersect`: volume di sovrapposizione `> 1e-4` mm3 (o penetrazione di superficie);
//! * `touch`: distanza `<= 0,05` mm senza sovrapposizione;
//! * `clearance`: `0,05 < d <= 5,0` mm (o gioco dichiarato);
//! * `separate`: `d > 5,0` mm.

#![allow(clippy::needless_range_loop)]

use serde_json::{Value, json};
use sloth_diag::{Diagnostic, Pos, Span};
use sloth_kernel::{Mesh, Vec3};
use std::collections::{BTreeMap, HashMap};

/// Identificatore dello schema JSON pubblicato da `sloth schema inspect`.
pub const SCHEMA_ID: &str = "sloth.inspect/1";
/// Volume minimo di sovrapposizione (mm3) per `intersect`.
pub const OVERLAP_MM3: f64 = 1e-4;
/// Distanza massima (mm) per `touch`.
pub const TOUCH_MM: f64 = 0.05;
/// Distanza massima (mm) per `clearance`.
pub const SEPARATE_MM: f64 = 5.0;
/// Massimo di raggi campionati per lo spessore minimo.
const THICKNESS_SAMPLES: usize = 1000;

fn comp(v: Vec3, a: usize) -> f64 {
    match a {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    }
}

fn axis_name(a: usize) -> &'static str {
    ["x", "y", "z"][a]
}

fn r3(x: f64) -> f64 {
    let v = (x * 1000.0).round() / 1000.0;
    if v == 0.0 { 0.0 } else { v }
}

fn p3(v: Vec3) -> Value {
    json!([r3(v.x), r3(v.y), r3(v.z)])
}

/// Decodifica un STL binario (come scritto da `sloth-export`) in una mesh saldata per bit.
pub fn decode_stl(bytes: &[u8]) -> Option<Mesh> {
    if bytes.len() < 84 {
        return None;
    }
    let n = u32::from_le_bytes(bytes[80..84].try_into().ok()?) as usize;
    if bytes.len() != 84 + 50 * n {
        return None;
    }
    let mut index: HashMap<[u32; 3], u32> = HashMap::new();
    let mut vertices = Vec::new();
    let mut triangles = Vec::with_capacity(n);
    let f = |o: usize| f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap_or([0; 4]));
    for t in 0..n {
        let base = 84 + 50 * t + 12;
        let mut tri = [0u32; 3];
        for (k, slot) in tri.iter_mut().enumerate() {
            let o = base + 12 * k;
            let (x, y, z) = (f(o), f(o + 4), f(o + 8));
            let key = [x.to_bits(), y.to_bits(), z.to_bits()];
            *slot = *index.entry(key).or_insert_with(|| {
                vertices.push(Vec3::new(f64::from(x), f64::from(y), f64::from(z)));
                (vertices.len() - 1) as u32
            });
        }
        triangles.push(tri);
    }
    Some(Mesh::new(vertices, triangles))
}

fn tri_pts(m: &Mesh, t: [u32; 3]) -> [Vec3; 3] {
    [
        m.vertices[t[0] as usize],
        m.vertices[t[1] as usize],
        m.vertices[t[2] as usize],
    ]
}

fn normal_area(p: &[Vec3; 3]) -> (Vec3, f64) {
    let c = p[1].sub(p[0]).cross(p[2].sub(p[0]));
    let len = c.length();
    if len < 1e-18 {
        (Vec3::new(0.0, 0.0, 0.0), 0.0)
    } else {
        (c.scale(1.0 / len), 0.5 * len)
    }
}

// ---------------------------------------------------------------- union-find

struct Dsu(Vec<usize>);

impl Dsu {
    fn new(n: usize) -> Self {
        Dsu((0..n).collect())
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.0[ra.max(rb)] = ra.min(rb);
        }
    }
}

// ------------------------------------------------------------------ componenti

/// Numero di componenti connesse (per vertici condivisi).
pub fn components(mesh: &Mesh) -> usize {
    let mut d = Dsu::new(mesh.vertices.len());
    let mut used = vec![false; mesh.vertices.len()];
    for t in &mesh.triangles {
        for k in 0..3 {
            used[t[k] as usize] = true;
        }
        d.union(t[0] as usize, t[1] as usize);
        d.union(t[1] as usize, t[2] as usize);
    }
    let mut roots = std::collections::BTreeSet::new();
    for v in 0..used.len() {
        if used[v] {
            roots.insert(d.find(v));
        }
    }
    roots.len()
}

// ------------------------------------------------------------------------ piani

/// Piani principali: facce coplanari raggruppate per normale e offset (ordine per area).
pub fn principal_planes(mesh: &Mesh, max: usize) -> Vec<Value> {
    #[derive(Default)]
    struct Acc {
        area: f64,
        centroid: [f64; 3],
        normal: [f64; 3],
        offset: f64,
        tris: usize,
    }
    let mut groups: BTreeMap<(i64, i64, i64, i64), Acc> = BTreeMap::new();
    for t in &mesh.triangles {
        let p = tri_pts(mesh, *t);
        let (n, a) = normal_area(&p);
        if a <= 0.0 {
            continue;
        }
        let d = n.dot(p[0]);
        let key = (
            (n.x * 1000.0).round() as i64,
            (n.y * 1000.0).round() as i64,
            (n.z * 1000.0).round() as i64,
            (d * 100.0).round() as i64,
        );
        let g = groups.entry(key).or_default();
        let c = p[0].add(p[1]).add(p[2]).scale(1.0 / 3.0);
        g.area += a;
        g.tris += 1;
        g.centroid[0] += c.x * a;
        g.centroid[1] += c.y * a;
        g.centroid[2] += c.z * a;
        g.normal = [n.x, n.y, n.z];
        g.offset = d;
    }
    type Key = (i64, i64, i64, i64);
    let mut rows: Vec<(f64, Key, Acc)> = groups.into_iter().map(|(k, a)| (a.area, k, a)).collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    rows.into_iter()
        .take(max)
        .map(|(_, _, g)| {
            json!({
                "normal": [r3(g.normal[0]), r3(g.normal[1]), r3(g.normal[2])],
                "offset_mm": r3(g.offset),
                "area_mm2": r3(g.area),
                "centroid": [r3(g.centroid[0] / g.area), r3(g.centroid[1] / g.area), r3(g.centroid[2] / g.area)],
                "triangles": g.tris,
            })
        })
        .collect()
}

// ------------------------------------------------------------------------- fori

/// Fori cilindrici allineati agli assi: posizione, diametro, profondita', passante.
pub fn holes(mesh: &Mesh) -> Vec<Value> {
    let bb = mesh.aabb();
    let mut out: Vec<(usize, [f64; 3], f64, f64, bool)> = Vec::new();
    for axis in 0..3 {
        let (u, v) = match axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        // Triangoli candidati: parete parallela all'asse.
        let mut cand: Vec<usize> = Vec::new();
        let mut normals: Vec<Vec3> = Vec::new();
        for (i, t) in mesh.triangles.iter().enumerate() {
            let (n, a) = normal_area(&tri_pts(mesh, *t));
            normals.push(n);
            if a > 0.0 && comp(n, axis).abs() < 0.05 {
                cand.push(i);
            }
        }
        let mut dsu = Dsu::new(mesh.vertices.len());
        for &i in &cand {
            let t = mesh.triangles[i];
            dsu.union(t[0] as usize, t[1] as usize);
            dsu.union(t[1] as usize, t[2] as usize);
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &i in &cand {
            let r = dsu.find(mesh.triangles[i][0] as usize);
            groups.entry(r).or_default().push(i);
        }
        for tris in groups.values() {
            let mut verts: Vec<u32> = tris.iter().flat_map(|&i| mesh.triangles[i]).collect();
            verts.sort_unstable();
            verts.dedup();
            let mut uv: Vec<(i64, i64)> = verts
                .iter()
                .map(|&k| {
                    let p = mesh.vertices[k as usize];
                    (
                        (comp(p, u) * 1e4).round() as i64,
                        (comp(p, v) * 1e4).round() as i64,
                    )
                })
                .collect();
            uv.sort_unstable();
            uv.dedup();
            if uv.len() < 8 {
                continue;
            }
            let n = uv.len() as f64;
            let cu = uv.iter().map(|p| p.0 as f64 / 1e4).sum::<f64>() / n;
            let cv = uv.iter().map(|p| p.1 as f64 / 1e4).sum::<f64>() / n;
            let radii: Vec<f64> = uv
                .iter()
                .map(|p| (p.0 as f64 / 1e4 - cu).hypot(p.1 as f64 / 1e4 - cv))
                .collect();
            let rmean = radii.iter().sum::<f64>() / n;
            let rmin = radii.iter().cloned().fold(f64::MAX, f64::min);
            let rmax = radii.iter().cloned().fold(0.0, f64::max);
            if rmean < 1e-6 || rmax - rmin > 0.02 * rmean + 1e-6 {
                continue;
            }
            // Copertura angolare >= 300 gradi.
            let mut ang: Vec<f64> = uv
                .iter()
                .map(|p| (p.1 as f64 / 1e4 - cv).atan2(p.0 as f64 / 1e4 - cu))
                .collect();
            ang.sort_by(f64::total_cmp);
            let mut gap = ang[0] + std::f64::consts::TAU - ang[ang.len() - 1];
            for w in ang.windows(2) {
                gap = gap.max(w[1] - w[0]);
            }
            if gap > 60f64.to_radians() {
                continue;
            }
            // Normali verso l'asse = foro; verso l'esterno = perno (non riportato).
            let mut inward = 0.0;
            for &i in tris {
                let p = tri_pts(mesh, mesh.triangles[i]);
                let c = p[0].add(p[1]).add(p[2]).scale(1.0 / 3.0);
                let n = normals[i];
                inward += (cu - comp(c, u)) * comp(n, u) + (cv - comp(c, v)) * comp(n, v);
            }
            if inward <= 0.0 {
                continue;
            }
            let lo = verts
                .iter()
                .map(|&k| comp(mesh.vertices[k as usize], axis))
                .fold(f64::MAX, f64::min);
            let hi = verts
                .iter()
                .map(|&k| comp(mesh.vertices[k as usize], axis))
                .fold(f64::MIN, f64::max);
            let ext = comp(bb.max, axis) - comp(bb.min, axis);
            let mut center = [0.0; 3];
            center[u] = cu;
            center[v] = cv;
            center[axis] = (lo + hi) / 2.0;
            out.push((axis, center, 2.0 * rmean, hi - lo, hi - lo >= ext - 1e-3));
        }
    }
    out.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1[0].total_cmp(&b.1[0]))
            .then(a.1[1].total_cmp(&b.1[1]))
            .then(a.1[2].total_cmp(&b.1[2]))
    });
    out.into_iter()
        .map(|(axis, c, d, depth, through)| {
            json!({
                "axis": axis_name(axis),
                "center": [r3(c[0]), r3(c[1]), r3(c[2])],
                "diameter_mm": r3(d),
                "depth_mm": r3(depth),
                "through": through,
            })
        })
        .collect()
}

// -------------------------------------------------------------------- simmetrie

/// Piani di simmetria speculare passanti per il centro del riquadro (`x`, `y`, `z`).
pub fn symmetries(mesh: &Mesh) -> Vec<&'static str> {
    let bb = mesh.aabb();
    let c = bb.center();
    let diag = bb.size().length();
    let tol = (1e-5 * diag).max(1e-3);
    let cell = tol * 4.0;
    let key = |p: Vec3| {
        (
            (p.x / cell).floor() as i64,
            (p.y / cell).floor() as i64,
            (p.z / cell).floor() as i64,
        )
    };
    let mut grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for (i, p) in mesh.vertices.iter().enumerate() {
        grid.entry(key(*p)).or_default().push(i);
    }
    let mut res = Vec::new();
    for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
        let mut ok = !mesh.vertices.is_empty();
        'v: for p in &mesh.vertices {
            let mut q = [p.x, p.y, p.z];
            q[axis] = 2.0 * comp(c, axis) - q[axis];
            let q = Vec3::new(q[0], q[1], q[2]);
            let (kx, ky, kz) = key(q);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(l) = grid.get(&(kx + dx, ky + dy, kz + dz))
                            && l.iter().any(|&j| mesh.vertices[j].sub(q).length() <= tol)
                        {
                            continue 'v;
                        }
                    }
                }
            }
            ok = false;
            break;
        }
        if ok {
            res.push(name);
        }
    }
    res
}

// --------------------------------------------------------------------- spessore

fn ray_tri(o: Vec3, d: Vec3, p: &[Vec3; 3]) -> Option<f64> {
    let e1 = p[1].sub(p[0]);
    let e2 = p[2].sub(p[0]);
    let h = d.cross(e2);
    let a = e1.dot(h);
    if a.abs() < 1e-14 {
        return None;
    }
    let f = 1.0 / a;
    let s = o.sub(p[0]);
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = f * d.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f * e2.dot(q);
    (t > 1e-6).then_some(t)
}

/// Spessore minimo: distanza lungo la normale interna fino alla parete opposta, su un
/// campione deterministico di triangoli. Restituisce `(mm, posizione a meta' spessore)`.
pub fn min_thickness(mesh: &Mesh) -> Option<(f64, Vec3)> {
    let tris: Vec<[Vec3; 3]> = mesh.triangles.iter().map(|t| tri_pts(mesh, *t)).collect();
    let stride = (tris.len() / THICKNESS_SAMPLES).max(1);
    let mut best: Option<(f64, Vec3)> = None;
    for i in (0..tris.len()).step_by(stride) {
        let (n, a) = normal_area(&tris[i]);
        if a <= 0.0 {
            continue;
        }
        let c = tris[i][0].add(tris[i][1]).add(tris[i][2]).scale(1.0 / 3.0);
        let dir = n.scale(-1.0);
        let mut near = f64::MAX;
        for (j, p) in tris.iter().enumerate() {
            if j != i
                && let Some(t) = ray_tri(c, dir, p)
            {
                near = near.min(t);
            }
        }
        if near < f64::MAX && best.is_none_or(|b| near < b.0) {
            best = Some((near, c.add(dir.scale(near / 2.0))));
        }
    }
    best
}

// ---------------------------------------------------------------------- ispezione

/// Ispezione completa di una parte, come JSON conforme a [`schema`].
pub fn inspect_part(name: &str, mesh: &Mesh) -> Value {
    let bb = mesh.aabb();
    let size = bb.size();
    let thick = min_thickness(mesh);
    json!({
        "name": name,
        "bbox": { "min": p3(bb.min), "max": p3(bb.max), "size": p3(size) },
        "volume_mm3": r3(mesh.volume_mm3()),
        "components": components(mesh),
        "holes": holes(mesh),
        "planes": principal_planes(mesh, 12),
        "symmetries": symmetries(mesh),
        "min_thickness": thick.map_or(Value::Null, |(t, p)| json!({"mm": r3(t), "position": p3(p)})),
    })
}

/// Schema JSON (draft 2020-12) di `sloth inspect --format json` (BR-01).
pub fn schema() -> Value {
    let vec3 = json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3});
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": SCHEMA_ID,
        "title": "sloth inspect",
        "type": "object",
        "required": ["file", "parts", "contacts"],
        "properties": {
            "file": {"type": "string"},
            "parts": {"type": "array", "items": {
                "type": "object",
                "required": ["name", "bbox", "volume_mm3", "components", "holes", "planes", "symmetries", "min_thickness"],
                "properties": {
                    "name": {"type": "string"},
                    "bbox": {"type": "object", "required": ["min", "max", "size"],
                        "properties": {"min": vec3, "max": vec3, "size": vec3}},
                    "volume_mm3": {"type": "number"},
                    "components": {"type": "integer", "minimum": 0},
                    "holes": {"type": "array", "items": {"type": "object",
                        "required": ["axis", "center", "diameter_mm", "depth_mm", "through"],
                        "properties": {
                            "axis": {"enum": ["x", "y", "z"]},
                            "center": vec3,
                            "diameter_mm": {"type": "number"},
                            "depth_mm": {"type": "number"},
                            "through": {"type": "boolean"}}}},
                    "planes": {"type": "array", "items": {"type": "object",
                        "required": ["normal", "offset_mm", "area_mm2", "centroid", "triangles"],
                        "properties": {"normal": vec3, "offset_mm": {"type": "number"},
                            "area_mm2": {"type": "number"}, "centroid": vec3,
                            "triangles": {"type": "integer"}}}},
                    "symmetries": {"type": "array", "items": {"enum": ["x", "y", "z"]}},
                    "min_thickness": {"oneOf": [{"type": "null"}, {"type": "object",
                        "required": ["mm", "position"],
                        "properties": {"mm": {"type": "number"}, "position": vec3}}]}
                }}},
            "contacts": {"type": "array", "items": {"type": "object",
                "required": ["a", "b", "relation", "gap_mm", "overlap_mm3"],
                "properties": {
                    "a": {"type": "string"}, "b": {"type": "string"},
                    "relation": {"enum": ["intersect", "touch", "clearance", "separate"]},
                    "gap_mm": {"type": ["number", "null"]},
                    "overlap_mm3": {"type": "number"},
                    "declared_clearance_mm": {"type": "number"},
                    "within_tolerance": {"type": "boolean"}}}}
        }
    })
}

// ------------------------------------------------------------------------ contatti

/// Esito di una coppia di parti.
#[derive(Debug, Clone, PartialEq)]
pub struct Contact {
    pub relation: &'static str,
    /// Distanza minima in mm; `None` se oltre [`SEPARATE_MM`] o in sovrapposizione.
    pub gap_mm: Option<f64>,
    /// Volume di sovrapposizione stimato (mm3), 0 se non c'e'.
    pub overlap_mm3: f64,
}

fn aabb_dist(a: &[Vec3; 3], b: &[Vec3; 3]) -> f64 {
    let mut s = 0.0;
    for ax in 0..3 {
        let (amin, amax) = a.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(comp(*p, ax)), hi.max(comp(*p, ax)))
        });
        let (bmin, bmax) = b.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(comp(*p, ax)), hi.max(comp(*p, ax)))
        });
        let d = (amin - bmax).max(bmin - amax).max(0.0);
        s += d * d;
    }
    s.sqrt()
}

fn pt_tri(p: Vec3, t: &[Vec3; 3]) -> f64 {
    // Punto piu' vicino su un triangolo (Voronoi, Ericson cap. 5).
    let (a, b, c) = (t[0], t[1], t[2]);
    let ab = b.sub(a);
    let ac = c.sub(a);
    let ap = p.sub(a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    let q = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = p.sub(b);
        let (d3, d4) = (ab.dot(bp), ac.dot(bp));
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else {
            let vc = d1 * d4 - d3 * d2;
            if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                a.add(ab.scale(d1 / (d1 - d3)))
            } else {
                let cp = p.sub(c);
                let (d5, d6) = (ab.dot(cp), ac.dot(cp));
                if d6 >= 0.0 && d5 <= d6 {
                    c
                } else {
                    let vb = d5 * d2 - d1 * d6;
                    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                        a.add(ac.scale(d2 / (d2 - d6)))
                    } else {
                        let va = d3 * d6 - d5 * d4;
                        if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
                            b.add(c.sub(b).scale((d4 - d3) / ((d4 - d3) + (d5 - d6))))
                        } else {
                            let den = 1.0 / (va + vb + vc);
                            a.add(ab.scale(vb * den)).add(ac.scale(vc * den))
                        }
                    }
                }
            }
        }
    };
    p.sub(q).length()
}

fn seg_seg(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> f64 {
    let (d1, d2, r) = (q1.sub(p1), q2.sub(p2), p1.sub(p2));
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    let (s, t);
    if a <= 1e-18 && e <= 1e-18 {
        return r.length();
    }
    if a <= 1e-18 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= 1e-18 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let mut s0 = if den > 1e-18 {
                ((b * f - c * e) / den).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                t0 = 0.0;
                s0 = (-c / a).clamp(0.0, 1.0);
            } else if t0 > 1.0 {
                t0 = 1.0;
                s0 = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = s0;
            t = t0;
        }
    }
    p1.add(d1.scale(s)).sub(p2.add(d2.scale(t))).length()
}

fn tri_tri(a: &[Vec3; 3], b: &[Vec3; 3]) -> f64 {
    let mut d = f64::MAX;
    for p in a {
        d = d.min(pt_tri(*p, b));
    }
    for p in b {
        d = d.min(pt_tri(*p, a));
    }
    for i in 0..3 {
        for j in 0..3 {
            d = d.min(seg_seg(a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3]));
        }
    }
    d
}

fn inflate_filter(src: &Mesh, other: &sloth_kernel::Aabb, margin: f64) -> Vec<[Vec3; 3]> {
    src.triangles
        .iter()
        .map(|t| tri_pts(src, *t))
        .filter(|p| {
            (0..3).all(|ax| {
                let lo = p.iter().map(|v| comp(*v, ax)).fold(f64::MAX, f64::min);
                let hi = p.iter().map(|v| comp(*v, ax)).fold(f64::MIN, f64::max);
                hi >= comp(other.min, ax) - margin && lo <= comp(other.max, ax) + margin
            })
        })
        .collect()
}

fn pierces(a: &[[Vec3; 3]], b: &[[Vec3; 3]]) -> bool {
    const EPS: f64 = 1e-6;
    for t in a {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            for u in b {
                let (n, area) = normal_area(u);
                if area <= 0.0 {
                    continue;
                }
                let (sp, sq) = (n.dot(p.sub(u[0])), n.dot(q.sub(u[0])));
                if !((sp > EPS && sq < -EPS) || (sp < -EPS && sq > EPS)) {
                    continue;
                }
                let x = p.add(q.sub(p).scale(sp / (sp - sq)));
                let inside = (0..3).all(|i| {
                    let e = u[(i + 1) % 3].sub(u[i]);
                    n.dot(e.cross(x.sub(u[i]))) > EPS * e.length()
                });
                if inside {
                    return true;
                }
            }
        }
    }
    false
}

fn column_intervals(tris: &[[Vec3; 3]], x: f64, y: f64) -> Vec<f64> {
    let mut zs = Vec::new();
    for p in tris {
        let (n, a) = normal_area(p);
        if a <= 0.0 || n.z.abs() < 1e-12 {
            continue;
        }
        let o = Vec3::new(x, y, -1e9);
        if let Some(t) = ray_tri(o, Vec3::new(0.0, 0.0, 1.0), p) {
            zs.push(-1e9 + t);
        }
    }
    zs.sort_by(f64::total_cmp);
    zs
}

fn overlap_len(a: &[f64], b: &[f64]) -> f64 {
    let mut total = 0.0;
    for ia in a.as_chunks::<2>().0 {
        for ib in b.as_chunks::<2>().0 {
            total += (ia[1].min(ib[1]) - ia[0].max(ib[0])).max(0.0);
        }
    }
    total
}

/// Volume di sovrapposizione stimato: lunghezza esatta lungo z su una griglia xy (max 64x64).
pub fn overlap_volume(a: &Mesh, b: &Mesh) -> f64 {
    let (ba, bb) = (a.aabb(), b.aabb());
    let lo = |ax| comp(ba.min, ax).max(comp(bb.min, ax));
    let hi = |ax| comp(ba.max, ax).min(comp(bb.max, ax));
    if (0..3).any(|ax| hi(ax) <= lo(ax)) {
        return 0.0;
    }
    let ta: Vec<[Vec3; 3]> = a.triangles.iter().map(|t| tri_pts(a, *t)).collect();
    let tb: Vec<[Vec3; 3]> = b.triangles.iter().map(|t| tri_pts(b, *t)).collect();
    let n = 64usize;
    let (dx, dy) = ((hi(0) - lo(0)) / n as f64, (hi(1) - lo(1)) / n as f64);
    let mut vol = 0.0;
    for i in 0..n {
        for j in 0..n {
            let x = lo(0) + (i as f64 + 0.5 + 1.3e-7) * dx;
            let y = lo(1) + (j as f64 + 0.5 + 2.9e-7) * dy;
            let za = column_intervals(&ta, x, y);
            let zb = column_intervals(&tb, x, y);
            vol += overlap_len(&za, &zb) * dx * dy;
        }
    }
    vol
}

/// Classifica una coppia di parti con le soglie fisse di T1.
pub fn classify_contact(a: &Mesh, b: &Mesh) -> Contact {
    let (ba, bb) = (a.aabb(), b.aabb());
    let fa = inflate_filter(a, &bb, SEPARATE_MM);
    let fb = inflate_filter(b, &ba, SEPARATE_MM);
    if fa.is_empty() || fb.is_empty() {
        return Contact {
            relation: "separate",
            gap_mm: None,
            overlap_mm3: 0.0,
        };
    }
    if pierces(&fa, &fb) || pierces(&fb, &fa) {
        let v = overlap_volume(a, b);
        return Contact {
            relation: "intersect",
            gap_mm: None,
            overlap_mm3: v,
        };
    }
    let v = overlap_volume(a, b);
    if v > OVERLAP_MM3 {
        return Contact {
            relation: "intersect",
            gap_mm: None,
            overlap_mm3: v,
        };
    }
    let mut best = f64::MAX;
    for ta in &fa {
        for tb in &fb {
            if aabb_dist(ta, tb) < best {
                best = best.min(tri_tri(ta, tb));
            }
        }
    }
    let (relation, gap_mm) = if best <= TOUCH_MM {
        ("touch", Some(best))
    } else if best <= SEPARATE_MM {
        ("clearance", Some(best))
    } else {
        ("separate", None)
    };
    Contact {
        relation,
        gap_mm,
        overlap_mm3: 0.0,
    }
}

/// Riga JSON di una coppia; con `declared` (gioco dichiarato, mm) aggiunge la tolleranza.
pub fn contact_row(a: &str, b: &str, c: &Contact, declared: Option<f64>) -> Value {
    let mut row = json!({
        "a": a,
        "b": b,
        "relation": c.relation,
        "gap_mm": c.gap_mm.map_or(Value::Null, |g| json!(r3(g))),
        "overlap_mm3": (c.overlap_mm3 * 1e6).round() / 1e6,
    });
    if let Some(d) = declared {
        let ok = c.gap_mm.is_some_and(|g| (g - d).abs() <= 0.05);
        row["declared_clearance_mm"] = json!(d);
        row["within_tolerance"] = json!(ok);
    }
    row
}

// ------------------------------------------------------------------- SLO-W0101

/// Conteggio di elementi selezionati da un selettore semantico (per nome).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectorCount {
    pub name: String,
    pub count: usize,
}

/// `SLO-W0101` (US-02 AC-03): un selettore cambia conteggio o diventa vuoto dopo una modifica.
pub fn selector_changes(before: &[SelectorCount], after: &[SelectorCount]) -> Vec<Diagnostic> {
    let prev: BTreeMap<&str, usize> = before.iter().map(|s| (s.name.as_str(), s.count)).collect();
    let mut out = Vec::new();
    for s in after {
        let Some(&b) = prev.get(s.name.as_str()) else {
            continue;
        };
        if b == s.count && s.count != 0 {
            continue;
        }
        if b == s.count && b == 0 {
            continue; // era gia' vuoto: nessun cambiamento da segnalare
        }
        let msg = if s.count == 0 {
            format!("semantic selector `{}` is now empty (was {b})", s.name)
        } else {
            format!(
                "semantic selector `{}` changed its count: {b} before, {} after",
                s.name, s.count
            )
        };
        let pos = Pos {
            line: 0,
            col: 0,
            offset: 0,
        };
        let span = Span {
            file: String::new(),
            start: pos,
            end: pos,
        };
        let mut d = Diagnostic::new("W0101", msg, span);
        d.code = "SLO-W0101".to_string();
        d.data = json!({"selector": s.name, "before": b, "after": s.count});
        out.push(d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sloth_kernel::primitives::{tessellate_box, tessellate_cylinder};

    fn shifted(mut m: Mesh, x: f64, y: f64, z: f64) -> Mesh {
        for v in &mut m.vertices {
            *v = v.add(Vec3::new(x, y, z));
        }
        m
    }

    /// Tubo (cilindro cavo) fatto a mano: parete esterna, parete interna, due corone.
    fn tube(ro: f64, ri: f64, h: f64, n: usize) -> Mesh {
        let mut v = Vec::new();
        for z in [0.0, h] {
            for r in [ro, ri] {
                for k in 0..n {
                    let a = std::f64::consts::TAU * k as f64 / n as f64;
                    v.push(Vec3::new(r * a.cos(), r * a.sin(), z));
                }
            }
        }
        let idx = |layer: usize, ring: usize, k: usize| (layer * 2 * n + ring * n + (k % n)) as u32;
        let mut t = Vec::new();
        for k in 0..n {
            // esterna (ring 0), normale in fuori
            t.push([idx(0, 0, k), idx(0, 0, k + 1), idx(1, 0, k + 1)]);
            t.push([idx(0, 0, k), idx(1, 0, k + 1), idx(1, 0, k)]);
            // interna (ring 1), normale verso l'asse
            t.push([idx(0, 1, k), idx(1, 1, k + 1), idx(0, 1, k + 1)]);
            t.push([idx(0, 1, k), idx(1, 1, k), idx(1, 1, k + 1)]);
            // corona sopra (+z) e sotto (-z)
            t.push([idx(1, 0, k), idx(1, 0, k + 1), idx(1, 1, k + 1)]);
            t.push([idx(1, 0, k), idx(1, 1, k + 1), idx(1, 1, k)]);
            t.push([idx(0, 0, k), idx(0, 1, k + 1), idx(0, 0, k + 1)]);
            t.push([idx(0, 0, k), idx(0, 1, k), idx(0, 1, k + 1)]);
        }
        Mesh::new(v, t)
    }

    #[test]
    fn box_basics_are_exact_and_deterministic() {
        let m = tessellate_box(10.0, 20.0, 30.0, false);
        let a = inspect_part("A", &m);
        assert_eq!(a, inspect_part("A", &m));
        assert_eq!(a["volume_mm3"], json!(6000.0));
        assert_eq!(a["components"], json!(1));
        assert_eq!(a["bbox"]["size"], json!([10.0, 20.0, 30.0]));
        assert_eq!(a["holes"], json!([]));
        assert_eq!(a["planes"].as_array().map(Vec::len), Some(6));
        assert_eq!(a["symmetries"], json!(["x", "y", "z"]));
        assert_eq!(a["min_thickness"]["mm"], json!(10.0));
    }

    #[test]
    fn two_components_are_counted() {
        let mut m = tessellate_box(5.0, 5.0, 5.0, false);
        m.append(&shifted(
            tessellate_box(5.0, 5.0, 5.0, false),
            20.0,
            0.0,
            0.0,
        ));
        assert_eq!(components(&m), 2);
    }

    #[test]
    fn through_hole_is_found_with_diameter_and_depth() {
        let m = tube(10.0, 3.0, 8.0, 24);
        let h = holes(&m);
        assert_eq!(h.len(), 1, "{h:?}");
        assert_eq!(h[0]["axis"], json!("z"));
        assert_eq!(h[0]["through"], json!(true));
        assert_eq!(h[0]["depth_mm"], json!(8.0));
        let d = h[0]["diameter_mm"].as_f64().unwrap_or(0.0);
        assert!((d - 6.0).abs() < 1e-3, "{d}");
        // la parete esterna (normali in fuori) non e' un foro
        assert!(holes(&tessellate_cylinder(5.0, 5.0, 8.0, 24, false)).is_empty());
    }

    #[test]
    fn asymmetric_part_loses_the_mirror_plane() {
        let mut m = tessellate_box(10.0, 10.0, 10.0, true);
        m.append(&shifted(tessellate_box(2.0, 2.0, 2.0, true), 8.0, 0.0, 0.0));
        let s = symmetries(&m);
        assert!(
            !s.contains(&"x") && s.contains(&"y") && s.contains(&"z"),
            "{s:?}"
        );
    }

    #[test]
    fn contact_thresholds_are_fixed() {
        let a = tessellate_box(10.0, 10.0, 10.0, false);
        let at = |dx: f64| shifted(tessellate_box(10.0, 10.0, 10.0, false), dx, 0.0, 0.0);
        let c = classify_contact(&a, &at(5.0));
        assert_eq!(c.relation, "intersect");
        assert!((c.overlap_mm3 - 500.0).abs() < 1.0, "{}", c.overlap_mm3);
        assert_eq!(classify_contact(&a, &at(10.0)).relation, "touch");
        assert_eq!(classify_contact(&a, &at(10.04)).relation, "touch");
        let c = classify_contact(&a, &at(10.3));
        assert_eq!(c.relation, "clearance");
        assert!((c.gap_mm.unwrap_or(0.0) - 0.3).abs() < 1e-6);
        assert_eq!(classify_contact(&a, &at(15.0)).relation, "clearance");
        assert_eq!(classify_contact(&a, &at(15.5)).relation, "separate");
        assert_eq!(classify_contact(&a, &at(50.0)).relation, "separate");
        // contenimento totale
        let inner = shifted(tessellate_box(2.0, 2.0, 2.0, false), 4.0, 4.0, 4.0);
        assert_eq!(classify_contact(&a, &inner).relation, "intersect");
    }

    #[test]
    fn declared_clearance_is_checked() {
        let c = Contact {
            relation: "clearance",
            gap_mm: Some(0.5),
            overlap_mm3: 0.0,
        };
        assert_eq!(
            contact_row("a", "b", &c, Some(0.3))["within_tolerance"],
            json!(false)
        );
        assert_eq!(
            contact_row("a", "b", &c, Some(0.5))["within_tolerance"],
            json!(true)
        );
    }

    #[test]
    fn stl_roundtrip_decodes_to_same_volume() {
        let m = tessellate_box(3.0, 4.0, 5.0, false);
        let bytes = sloth_export::stl::encode_stl_binary(&m, "t", "p").unwrap_or_default();
        let back = decode_stl(&bytes);
        assert!(back.is_some_and(|b| (b.volume_mm3() - 60.0).abs() < 1e-4));
        assert!(decode_stl(&bytes[..90]).is_none());
    }

    #[test]
    fn selector_warning_fires_on_change_and_empty_only() {
        let s = |n: &str, c| SelectorCount {
            name: n.to_string(),
            count: c,
        };
        let same = selector_changes(&[s("top", 4)], &[s("top", 4)]);
        assert!(same.is_empty());
        let moved = selector_changes(&[s("top", 4)], &[s("top", 6)]);
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].code, "SLO-W0101");
        let empty = selector_changes(&[s("top", 4)], &[s("top", 0)]);
        assert!(empty[0].message.contains("empty"));
        assert!(selector_changes(&[s("top", 0)], &[s("top", 0)]).is_empty());
        assert!(selector_changes(&[], &[s("new", 3)]).is_empty());
    }

    #[test]
    fn schema_declares_required_fields() {
        let s = schema();
        assert_eq!(s["$id"], json!(SCHEMA_ID));
        assert!(
            s["properties"]["parts"]["items"]["required"]
                .as_array()
                .is_some_and(|r| r.contains(&json!("min_thickness")))
        );
    }
}
