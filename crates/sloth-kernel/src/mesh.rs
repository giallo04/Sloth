// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Rappresentazione mesh triangolare e metriche topologiche/geometriche (M-07).

use serde::{Deserialize, Serialize};
use sloth_ir::Mat4;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    pub fn scale(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn normalize(self) -> Self {
        let len = self.length();
        if len > 1e-12 {
            self.scale(1.0 / len)
        } else {
            Vec3::ZERO
        }
    }

    pub fn transform(self, m: &Mat4) -> Self {
        let a = &m.0;
        let x = a[0] * self.x + a[1] * self.y + a[2] * self.z + a[3];
        let y = a[4] * self.x + a[5] * self.y + a[6] * self.z + a[7];
        let z = a[8] * self.x + a[9] * self.y + a[10] * self.z + a[11];
        let w = a[12] * self.x + a[13] * self.y + a[14] * self.z + a[15];
        if (w - 1.0).abs() > 1e-12 && w.abs() > 1e-12 {
            Self::new(x / w, y / w, z / w)
        } else {
            Self::new(x, y, z)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn size(&self) -> Vec3 {
        self.max.sub(self.min)
    }

    pub fn center(&self) -> Vec3 {
        self.min.add(self.max).scale(0.5)
    }

    pub fn intersects(&self, other: &Aabb) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
            && self.min.z <= other.max.z
            && self.max.z >= other.min.z
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ManifoldCheck {
    pub is_closed_manifold: bool,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    /// Volume con segno > 0: le normali puntano verso l'esterno.
    pub is_outward_oriented: bool,
    /// Posizione media (mm) dei bordi aperti o non-manifold, se presenti (M1 US-02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defect_center: Option<[f64; 3]>,
}

impl ManifoldCheck {
    /// Chiusa, 2-manifold e con normali uscenti.
    pub fn is_valid_solid(&self) -> bool {
        self.is_closed_manifold && self.is_outward_oriented
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeshStats {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub volume_mm3: f64,
    pub area_mm2: f64,
    pub aabb: Aabb,
    pub manifold: ManifoldCheck,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// Id di regione (colore/materiale) per triangolo, parallelo a `triangles`.
    /// Vuoto = mesh senza regioni (tutte 0). Mai valorizzato con soli zeri.
    #[serde(default)]
    pub regions: Vec<u32>,
    /// Nome materiale per id di regione (popolato dal builtin `material`), ordinato per id.
    #[serde(default)]
    pub region_names: Vec<(u32, String)>,
}

impl AsRef<Mesh> for Mesh {
    fn as_ref(&self) -> &Mesh {
        self
    }
}

impl Mesh {
    /// Stampa su stderr i dettagli geometrici degli spigoli non-manifold e di bordo.
    pub fn debug_topology(&self, label: &str) {
        let mut directed_edges: HashMap<(u32, u32), u32> = HashMap::new();
        for &[a, b, c] in &self.triangles {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                *directed_edges.entry((u, v)).or_insert(0) += 1;
            }
        }

        let mut boundary = Vec::new();
        let mut non_manifold = Vec::new();

        for (&(u, v), &count) in &directed_edges {
            if count > 1 {
                non_manifold.push((u, v, count));
            }
            if !directed_edges.contains_key(&(v, u)) {
                boundary.push((u, v));
            }
        }

        eprintln!(
            "=== [TOPOLOGY DEBUG: {label}] tris={}, verts={}, boundary={}, non_manifold={} ===",
            self.triangles.len(),
            self.vertices.len(),
            boundary.len(),
            non_manifold.len()
        );

        for (i, &(u, v)) in boundary.iter().take(10).enumerate() {
            let pu = self.vertices[u as usize];
            let pv = self.vertices[v as usize];
            eprintln!(
                "  boundary[{i}]: ({:.4}, {:.4}, {:.4}) -> ({:.4}, {:.4}, {:.4}) [len={:.6}]",
                pu.x,
                pu.y,
                pu.z,
                pv.x,
                pv.y,
                pv.z,
                pv.sub(pu).length()
            );
        }

        for (i, &(u, v, c)) in non_manifold.iter().take(10).enumerate() {
            let pu = self.vertices[u as usize];
            let pv = self.vertices[v as usize];
            eprintln!(
                "  non_manifold[{i}] (x{c}): ({:.4}, {:.4}, {:.4}) -> ({:.4}, {:.4}, {:.4})",
                pu.x, pu.y, pu.z, pv.x, pv.y, pv.z
            );
        }
    }
    pub fn new(vertices: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Self {
        Self {
            vertices,
            triangles,
            regions: Vec::new(),
            region_names: Vec::new(),
        }
    }

    pub fn region_of(&self, tri: usize) -> u32 {
        self.regions.get(tri).copied().unwrap_or(0)
    }

    pub fn has_regions(&self) -> bool {
        self.regions.iter().any(|&r| r != 0)
    }

    /// Assegna una sola regione a tutti i triangoli (0 = nessuna regione).
    pub fn set_all_regions(&mut self, r: u32) {
        self.regions = if r == 0 {
            Vec::new()
        } else {
            vec![r; self.triangles.len()]
        };
    }

    /// Area per regione (per test e report).
    pub fn area_of_region(&self, r: u32) -> f64 {
        let mut area = 0.0;
        for (i, &[a, b, c]) in self.triangles.iter().enumerate() {
            if self.region_of(i) != r {
                continue;
            }
            let (a, b, c) = (
                self.vertices[a as usize],
                self.vertices[b as usize],
                self.vertices[c as usize],
            );
            area += 0.5 * b.sub(a).cross(c.sub(a)).length();
        }
        area
    }

    /// Contributo di volume (mm³, con segno) della regione `r`: somma dei tetraedri
    /// (centro dell'AABB, triangolo) per i soli triangoli di `r`. Su una mesh chiusa con
    /// normali uscenti la somma su tutte le regioni (0 compresa) vale `volume_mm3()`.
    pub fn volume_of_region(&self, r: u32) -> f64 {
        let c = self.aabb().center();
        let mut vol6 = 0.0;
        for (i, &[a, b, d]) in self.triangles.iter().enumerate() {
            if self.region_of(i) != r {
                continue;
            }
            let pa = self.vertices[a as usize].sub(c);
            let pb = self.vertices[b as usize].sub(c);
            let pd = self.vertices[d as usize].sub(c);
            vol6 += pa.dot(pb.cross(pd));
        }
        vol6 / 6.0
    }

    /// Nome materiale associato a una regione, se presente.
    pub fn name_of_region(&self, r: u32) -> Option<&str> {
        self.region_names
            .iter()
            .find(|(id, _)| *id == r)
            .map(|(_, n)| n.as_str())
    }

    /// Associa un nome a una regione (sostituisce quello esistente, mantiene l'ordine per id).
    pub fn set_region_name(&mut self, r: u32, name: &str) {
        self.region_names.retain(|(id, _)| *id != r);
        self.region_names.push((r, name.to_string()));
        self.region_names.sort_by_key(|(id, _)| *id);
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    pub fn triangle_normal(&self, tri: [u32; 3]) -> Vec3 {
        let a = self.vertices[tri[0] as usize];
        let b = self.vertices[tri[1] as usize];
        let c = self.vertices[tri[2] as usize];
        b.sub(a).cross(c.sub(a)).normalize()
    }

    pub fn transform(&mut self, mat: &Mat4) {
        for v in &mut self.vertices {
            *v = v.transform(mat);
        }
        // Se la trasformazione ha determinante negativo (specchio), inverti il winding
        let a = &mat.0;
        let det3 = a[0] * (a[5] * a[10] - a[6] * a[9]) - a[1] * (a[4] * a[10] - a[6] * a[8])
            + a[2] * (a[4] * a[9] - a[5] * a[8]);
        if det3 < 0.0 {
            for tri in &mut self.triangles {
                tri.swap(1, 2);
            }
        }
    }

    pub fn append(&mut self, other: &Mesh) {
        let colored = self.has_regions() || other.has_regions();
        let mut regions: Vec<u32> = if colored {
            (0..self.triangles.len())
                .map(|i| self.region_of(i))
                .collect()
        } else {
            Vec::new()
        };
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        for &[i0, i1, i2] in &other.triangles {
            self.triangles.push([base + i0, base + i1, base + i2]);
        }
        if colored {
            regions.extend((0..other.triangles.len()).map(|i| other.region_of(i)));
        }
        for (id, n) in &other.region_names {
            if self.name_of_region(*id).is_none() {
                self.set_region_name(*id, n);
            }
        }
        self.regions = regions;
    }

    /// Salda vertici coincidenti entro `eps` mm (essenziale dopo operazioni CSG per garantire 2-manifold).
    pub fn weld_vertices(&mut self, eps: f64) {
        if self.vertices.is_empty() {
            return;
        }
        let inv_eps = 1.0 / eps.max(1e-9);
        let mut grid: HashMap<(i64, i64, i64), u32> = HashMap::with_capacity(self.vertices.len());
        let mut remap = vec![0u32; self.vertices.len()];
        let mut new_verts = Vec::with_capacity(self.vertices.len());

        for (i, &v) in self.vertices.iter().enumerate() {
            let key = (
                (v.x * inv_eps).round() as i64,
                (v.y * inv_eps).round() as i64,
                (v.z * inv_eps).round() as i64,
            );
            if let Some(&idx) = grid.get(&key) {
                remap[i] = idx;
            } else {
                let idx = new_verts.len() as u32;
                new_verts.push(v);
                grid.insert(key, idx);
                remap[i] = idx;
            }
        }

        let colored = self.has_regions();
        let mut new_tris = Vec::with_capacity(self.triangles.len());
        let mut new_regions = Vec::new();
        for (ti, &[a, b, c]) in self.triangles.iter().enumerate() {
            let ra = remap[a as usize];
            let rb = remap[b as usize];
            let rc = remap[c as usize];
            if ra != rb && rb != rc && rc != ra {
                new_tris.push([ra, rb, rc]);
                if colored {
                    new_regions.push(self.region_of(ti));
                }
            }
        }
        self.vertices = new_verts;
        self.triangles = new_tris;
        self.regions = new_regions;
    }

    /// Suddivide gli spigoli che contengono vertici collineari interni (T-junction) generati dal BSP.
    pub fn stitch_t_junctions(&mut self, eps: f64) {
        if self.vertices.is_empty() || self.triangles.is_empty() {
            return;
        }
        let eps_sq = eps * eps;
        let colored = self.has_regions();
        // Cella adattiva alla scala della mesh (diagonale/64, minimo 0.05 mm): con celle fisse da
        // 0.05 mm uno spigolo da 50 mm attraversa ~1000 celle per asse.
        let diag = {
            let b = self.aabb();
            b.max.sub(b.min).length()
        };
        let cell_size = (diag / 64.0).max(eps * 10.0).max(0.05);
        let inv_cell = 1.0 / cell_size;

        let mut grid: HashMap<(i64, i64, i64), Vec<u32>> =
            HashMap::with_capacity(self.vertices.len());
        for (idx, &v) in self.vertices.iter().enumerate() {
            let key = (
                (v.x * inv_cell).floor() as i64,
                (v.y * inv_cell).floor() as i64,
                (v.z * inv_cell).floor() as i64,
            );
            grid.entry(key).or_default().push(idx as u32);
        }

        let mut cells: Vec<(i64, i64, i64)> = Vec::new();
        for _pass in 0..4 {
            // Vertici opposti di ogni spigolo (uno per ogni triangolo che lo contiene e che
            // sopravvive alla rimozione dei degeneri di `canonicalize`, |prodotto vettoriale|
            // >= 2e-12): vedi il controllo sul candidato piu' sotto.
            let mut apex: HashMap<(u32, u32), Vec<u32>> =
                HashMap::with_capacity(self.triangles.len() * 3 / 2);
            for &[a, b, c] in &self.triangles {
                for (u, v, w) in [(a, b, c), (b, c, a), (c, a, b)] {
                    let (pu, pv, pw) = (
                        self.vertices[u as usize],
                        self.vertices[v as usize],
                        self.vertices[w as usize],
                    );
                    if pv.sub(pu).cross(pw.sub(pu)).length() >= 2e-12 {
                        apex.entry((u.min(v), u.max(v))).or_default().push(w);
                    }
                }
            }
            let mut split_count = 0usize;
            let mut next_tris = Vec::with_capacity(self.triangles.len());
            let mut next_regions: Vec<u32> = Vec::new();

            for (ti, &[a, b, c]) in self.triangles.iter().enumerate() {
                let reg = self.region_of(ti);
                let edges = [(a, b, c), (b, c, a), (c, a, b)];
                let mut did_split = false;

                for (u, v, w) in edges {
                    let pu = self.vertices[u as usize];
                    let pv = self.vertices[v as usize];
                    let uv = pv.sub(pu);
                    let len_sq = uv.dot(uv);
                    if len_sq <= eps_sq {
                        continue;
                    }
                    let inv_len_sq = 1.0 / len_sq;

                    let min_x = pu.x.min(pv.x) - eps;
                    let max_x = pu.x.max(pv.x) + eps;
                    let min_y = pu.y.min(pv.y) - eps;
                    let max_y = pu.y.max(pv.y) + eps;
                    let min_z = pu.z.min(pv.z) - eps;
                    let max_z = pu.z.max(pv.z) + eps;

                    let gx0 = (min_x * inv_cell).floor() as i64;
                    let gx1 = (max_x * inv_cell).floor() as i64;
                    let gy0 = (min_y * inv_cell).floor() as i64;
                    let gy1 = (max_y * inv_cell).floor() as i64;
                    let gz0 = (min_z * inv_cell).floor() as i64;
                    let gz1 = (max_z * inv_cell).floor() as i64;

                    // Celle da visitare. Il bbox dello spigolo è O(L³/cella³) per spigoli lunghi e
                    // diagonali (1000³ celle per 50 mm a 0.05 mm): si cammina invece lungo il
                    // segmento (passo = mezza cella, ±1 cella attorno a ogni campione; eps <= cella/10
                    // quindi nessun candidato viene perso), in ordine fisso.
                    cells.clear();
                    let bbox_cells = (gx1 - gx0 + 1)
                        .saturating_mul(gy1 - gy0 + 1)
                        .saturating_mul(gz1 - gz0 + 1);
                    if bbox_cells <= 64 {
                        for gx in gx0..=gx1 {
                            for gy in gy0..=gy1 {
                                for gz in gz0..=gz1 {
                                    cells.push((gx, gy, gz));
                                }
                            }
                        }
                    } else {
                        let steps = ((len_sq.sqrt() / (cell_size * 0.5)).ceil() as usize).max(1);
                        // raggio di ricerca attorno al campione: copre la distanza dal campione più
                        // vicino lungo il segmento (cella/4) più eps
                        let r = cell_size * 0.25 + eps;
                        for s in 0..=steps {
                            let q = pu.add(uv.scale(s as f64 / steps as f64));
                            let lo = |c: f64| ((c - r) * inv_cell).floor() as i64;
                            let hi = |c: f64| ((c + r) * inv_cell).floor() as i64;
                            for cx in lo(q.x)..=hi(q.x) {
                                for cy in lo(q.y)..=hi(q.y) {
                                    for cz in lo(q.z)..=hi(q.z) {
                                        cells.push((cx, cy, cz));
                                    }
                                }
                            }
                        }
                        cells.sort_unstable();
                        cells.dedup();
                    }

                    let mut best_p: Option<(f64, u32)> = None;
                    for cell in &cells {
                        let Some(bucket) = grid.get(cell) else {
                            continue;
                        };
                        for &idx in bucket {
                            if idx == u || idx == v || idx == w {
                                continue;
                            }
                            let p = self.vertices[idx as usize];
                            if p.x < min_x
                                || p.x > max_x
                                || p.y < min_y
                                || p.y > max_y
                                || p.z < min_z
                                || p.z > max_z
                            {
                                continue;
                            }
                            // Apice opposto di un triangolo vero che sta fuori retta (> 1e-5 mm)
                            // o in un grappolo di vertici vicino a un estremo (<= 2 * eps): non e'
                            // una T-junction. Spezzare solo il triangolo adiacente su di lui
                            // aprirebbe un bordo libero. Se invece l'apice sta a meta' spigolo e
                            // sulla retta (d < 1e-5) il triangolo opposto collassa e la cucitura
                            // procede come sempre.
                            if apex
                                .get(&(u.min(v), u.max(v)))
                                .is_some_and(|opp| opp.contains(&idx))
                                && (uv.cross(p.sub(pu)).length() * inv_len_sq.sqrt() > 1e-5
                                    || p.sub(pu).length() <= 2.0 * eps
                                    || p.sub(pv).length() <= 2.0 * eps)
                            {
                                continue;
                            }
                            let up = p.sub(pu);
                            let t = up.dot(uv) * inv_len_sq;
                            if t <= 1e-6 || t >= 1.0 - 1e-6 {
                                continue;
                            }
                            let proj = pu.add(uv.scale(t));
                            let d_vec = p.sub(proj);
                            if d_vec.dot(d_vec) <= eps_sq {
                                // tie-break deterministico: distanza dal centro, poi indice minore
                                let better = best_p.is_none_or(|(bt, bi)| {
                                    let (a, b) = ((t - 0.5).abs(), (bt - 0.5).abs());
                                    a < b || (a == b && idx < bi)
                                });
                                if better {
                                    best_p = Some((t, idx));
                                }
                            }
                        }
                    }

                    if let Some((_, p_idx)) = best_p {
                        next_tris.push([u, p_idx, w]);
                        next_tris.push([p_idx, v, w]);
                        if colored {
                            next_regions.push(reg);
                            next_regions.push(reg);
                        }
                        split_count += 1;
                        did_split = true;
                        break;
                    }
                }

                if !did_split {
                    next_tris.push([a, b, c]);
                    if colored {
                        next_regions.push(reg);
                    }
                }
            }

            self.triangles = next_tris;
            self.regions = next_regions;
            if split_count == 0 {
                break;
            }
        }
    }

    pub fn aabb(&self) -> Aabb {
        if self.vertices.is_empty() {
            return Aabb {
                min: Vec3::ZERO,
                max: Vec3::ZERO,
            };
        }
        let mut min = self.vertices[0];
        let mut max = self.vertices[0];
        for &v in &self.vertices[1..] {
            min.x = min.x.min(v.x);
            min.y = min.y.min(v.y);
            min.z = min.z.min(v.z);
            max.x = max.x.max(v.x);
            max.y = max.y.max(v.y);
            max.z = max.z.max(v.z);
        }
        Aabb { min, max }
    }

    /// Volume firmato in mm³ (teorema della divergenza).
    pub fn signed_volume_mm3(&self) -> f64 {
        let mut vol6 = 0.0;
        for &[i0, i1, i2] in &self.triangles {
            let a = self.vertices[i0 as usize];
            let b = self.vertices[i1 as usize];
            let c = self.vertices[i2 as usize];
            vol6 += a.dot(b.cross(c));
        }
        vol6 / 6.0
    }

    /// Volume assoluto in mm^3 (invariato per i chiamanti esistenti).
    pub fn volume_mm3(&self) -> f64 {
        self.signed_volume_mm3().abs()
    }

    /// Area superficiale totale in mm².
    pub fn area_mm2(&self) -> f64 {
        let mut area = 0.0;
        for &[i0, i1, i2] in &self.triangles {
            let a = self.vertices[i0 as usize];
            let b = self.vertices[i1 as usize];
            let c = self.vertices[i2 as usize];
            area += 0.5 * b.sub(a).cross(c.sub(a)).length();
        }
        area
    }

    /// Controlla la topologia 2-manifold orientata sugli spigoli diretti.
    pub fn check_manifold(&self) -> ManifoldCheck {
        let mut directed_edges: HashMap<(u32, u32), u32> = HashMap::new();
        for &[a, b, c] in &self.triangles {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                *directed_edges.entry((u, v)).or_insert(0) += 1;
            }
        }
        let mut boundary_edges = 0;
        let mut non_manifold_edges = 0;
        let mut defect_sum = [0.0f64; 3];
        let mut defect_count = 0usize;
        for (&(u, v), &count) in &directed_edges {
            let is_nm = count > 1;
            let is_bd = !directed_edges.contains_key(&(v, u));
            if is_nm {
                non_manifold_edges += 1;
            }
            if is_bd {
                boundary_edges += 1;
            }
            if (is_nm || is_bd)
                && let (Some(va), Some(vb)) =
                    (self.vertices.get(u as usize), self.vertices.get(v as usize))
            {
                defect_sum[0] += 0.5 * (va.x + vb.x);
                defect_sum[1] += 0.5 * (va.y + vb.y);
                defect_sum[2] += 0.5 * (va.z + vb.z);
                defect_count += 1;
            }
        }
        let defect_center = (defect_count > 0).then(|| {
            let n = defect_count as f64;
            [defect_sum[0] / n, defect_sum[1] / n, defect_sum[2] / n]
        });
        ManifoldCheck {
            is_closed_manifold: !self.triangles.is_empty()
                && boundary_edges == 0
                && non_manifold_edges == 0,
            boundary_edges,
            non_manifold_edges,
            is_outward_oriented: self.signed_volume_mm3() > 0.0,
            defect_center,
        }
    }

    pub fn stats(&self) -> MeshStats {
        MeshStats {
            vertex_count: self.vertices.len(),
            triangle_count: self.triangles.len(),
            volume_mm3: self.volume_mm3(),
            area_mm2: self.area_mm2(),
            aabb: self.aabb(),
            manifold: self.check_manifold(),
        }
    }

    /// Ricuce micro-fessure e spigoli non-manifold residui dopo la quantizzazione f32.
    fn repair_after_quantization(&mut self) {
        for _iter in 0..5 {
            let chk = self.check_manifold();
            if chk.is_closed_manifold {
                return;
            }

            // 1. Ricuci eventuali T-junction create dal rounding f32
            self.stitch_t_junctions(5e-4);

            // 2. Identifica gli spigoli orientati duplicati (non-manifold) e di bordo
            // Collezioni ordinate: con `HashMap`/`HashSet` l'ordine di chiusura dei cicli, e quindi
            // la mesh prodotta, cambiava da un'esecuzione all'altra.
            let mut directed: BTreeMap<(u32, u32), Vec<usize>> = BTreeMap::new();
            for (ti, &[a, b, c]) in self.triangles.iter().enumerate() {
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    directed.entry((u, v)).or_default().push(ti);
                }
            }

            // 2a. Se uno spigolo orientato (u, v) compare >= 2 volte, scarta il triangolo più piccolo
            let mut drop_tri = vec![false; self.triangles.len()];
            let mut dropped_any = false;
            for ((_u, _v), tri_indices) in &directed {
                if tri_indices.len() > 1 {
                    let mut best_ti = tri_indices[0];
                    let mut best_area = -1.0f64;
                    for &ti in tri_indices {
                        let [a, b, c] = self.triangles[ti];
                        let va = self.vertices[a as usize];
                        let vb = self.vertices[b as usize];
                        let vc = self.vertices[c as usize];
                        let area = vb.sub(va).cross(vc.sub(va)).length();
                        if area > best_area {
                            best_area = area;
                            best_ti = ti;
                        }
                    }
                    for &ti in tri_indices {
                        if ti != best_ti && !drop_tri[ti] {
                            drop_tri[ti] = true;
                            dropped_any = true;
                        }
                    }
                }
            }
            if dropped_any {
                let mut kept = Vec::with_capacity(self.triangles.len());
                for (ti, tri) in self.triangles.iter().copied().enumerate() {
                    if !drop_tri[ti] {
                        kept.push(tri);
                    }
                }
                self.triangles = kept;
                continue;
            }

            // 3. Salda eventuali vertici difettosi molto vicini (< 2e-3 mm)
            let mut boundary_verts: Vec<u32> = Vec::new();
            for (&(u, v), list) in &directed {
                if list.len() > 1 || !directed.contains_key(&(v, u)) {
                    boundary_verts.push(u);
                    boundary_verts.push(v);
                }
            }
            boundary_verts.sort_unstable();
            boundary_verts.dedup();

            let mut remap: Vec<u32> = (0..self.vertices.len() as u32).collect();
            let mut merged_any = false;
            // Griglia uniforme (cella = soglia di fusione) al posto del confronto O(b²).
            // Stesso risultato: i candidati di ogni `vi` sono visitati in ordine di indice
            // crescente, come nella scansione lineare su `boundary_verts` (ordinato).
            const MERGE_DIST: f64 = 2e-3;
            let inv = 1.0 / MERGE_DIST;
            let cell_of = |p: Vec3| {
                (
                    (p.x * inv).floor() as i64,
                    (p.y * inv).floor() as i64,
                    (p.z * inv).floor() as i64,
                )
            };
            let mut bgrid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
            for &v in &boundary_verts {
                bgrid
                    .entry(cell_of(self.vertices[v as usize]))
                    .or_default()
                    .push(v);
            }
            let mut cand: Vec<u32> = Vec::new();
            for &vi in &boundary_verts {
                if remap[vi as usize] != vi {
                    continue;
                }
                let pi = self.vertices[vi as usize];
                let (cx, cy, cz) = cell_of(pi);
                cand.clear();
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            if let Some(list) = bgrid.get(&(cx + dx, cy + dy, cz + dz)) {
                                cand.extend(list.iter().copied().filter(|&vj| vj > vi));
                            }
                        }
                    }
                }
                cand.sort_unstable();
                for &vj in &cand {
                    if remap[vj as usize] != vj {
                        continue;
                    }
                    let pj = self.vertices[vj as usize];
                    if pi.sub(pj).length() < MERGE_DIST {
                        remap[vj as usize] = vi;
                        merged_any = true;
                    }
                }
            }

            if merged_any {
                let mut cleaned = Vec::with_capacity(self.triangles.len());
                for &[i0, i1, i2] in &self.triangles {
                    let a = remap[i0 as usize];
                    let b = remap[i1 as usize];
                    let c = remap[i2 as usize];
                    if a == b || b == c || c == a {
                        continue;
                    }
                    let tri = if a < b && a < c {
                        [a, b, c]
                    } else if b < c {
                        [b, c, a]
                    } else {
                        [c, a, b]
                    };
                    cleaned.push(tri);
                }
                cleaned.sort_unstable();
                cleaned.dedup();
                let face_set: HashSet<[u32; 3]> = cleaned.iter().copied().collect();
                self.triangles = cleaned
                    .into_iter()
                    .filter(|&[a, b, c]| !face_set.contains(&[a, c, b]))
                    .collect();
                continue;
            }

            // 4. Chiudi eventuali cicli chiusi di spigoli di bordo (supporta anche vertici pinch / a farfalla)
            let mut adj_boundary: HashMap<u32, Vec<u32>> = HashMap::new();
            let mut open_edges: BTreeSet<(u32, u32)> = BTreeSet::new();
            for &(u, v) in directed.keys() {
                if !directed.contains_key(&(v, u)) {
                    // Lo spigolo aperto (u -> v) richiede la chiusura opposta (v -> u)
                    adj_boundary.entry(v).or_default().push(u);
                    open_edges.insert((v, u));
                }
            }

            if !open_edges.is_empty() {
                let mut added_tris = false;
                while let Some(&(start, first_next)) = open_edges.iter().next() {
                    open_edges.remove(&(start, first_next));
                    let mut cycle = vec![start];
                    let mut cur = first_next;
                    let max_steps = open_edges.len() + 2;
                    for _ in 0..max_steps {
                        if cur == start {
                            break;
                        }
                        cycle.push(cur);
                        let next_opt = adj_boundary.get(&cur).and_then(|nbrs| {
                            nbrs.iter()
                                .copied()
                                .find(|&n| open_edges.contains(&(cur, n)))
                        });
                        if let Some(nxt) = next_opt {
                            open_edges.remove(&(cur, nxt));
                            cur = nxt;
                        } else {
                            break;
                        }
                    }

                    if cur == start && cycle.len() >= 3 {
                        for k in 1..(cycle.len() - 1) {
                            let a = cycle[0];
                            let b = cycle[k];
                            let c = cycle[k + 1];
                            if a == b || b == c || c == a {
                                continue;
                            }
                            let tri = if a < b && a < c {
                                [a, b, c]
                            } else if b < c {
                                [b, c, a]
                            } else {
                                [c, a, b]
                            };
                            self.triangles.push(tri);
                            added_tris = true;
                        }
                    }
                }
                if added_tris {
                    continue;
                }
            }

            break;
        }
    }
    /// Canonicalizzazione deterministica e pulizia topologica della mesh (§10.8).
    pub fn canonicalize(&mut self) {
        if self.vertices.is_empty() || self.triangles.is_empty() {
            self.vertices.clear();
            self.triangles.clear();
            return;
        }
        // Invariante: la canonicalizzazione non trasforma mai una mesh chiusa in una aperta.
        // La cucitura delle T-junction serve per i bordi liberi del BSP; su una mesh chiusa puo'
        // soltanto spezzare un lato senza il vicino (grappoli di vertici quasi coincidenti).
        // Se succede, si rifa' la canonicalizzazione senza cucitura.
        let start_closed = {
            let c = self.check_manifold();
            c.boundary_edges == 0 && c.non_manifold_edges == 0
        };
        let backup = start_closed.then(|| self.clone());
        self.canonicalize_with(true, true);
        let Some(original) = backup else {
            return;
        };
        // Si riprova togliendo prima la cucitura, poi anche saldatura e riparazione: la prima
        // puo' fondere vertici quasi coincidenti in spigoli non-manifold, che la seconda apre.
        for repair in [true, false] {
            let c = self.check_manifold();
            if c.boundary_edges == 0 && c.non_manifold_edges == 0 {
                return;
            }
            *self = original.clone();
            self.canonicalize_with(false, repair);
        }
    }

    fn canonicalize_with(&mut self, stitch: bool, repair: bool) {
        if self.vertices.is_empty() || self.triangles.is_empty() {
            self.vertices.clear();
            self.triangles.clear();
            return;
        }

        // 0. Salda e cuci T-junction in precisione f64 prima della quantizzazione f32
        if repair {
            self.weld_vertices(1e-5);
        }
        if stitch {
            self.stitch_t_junctions(2e-4);
        }

        // 1. Arrotonda le coordinate a f32 (round-to-nearest-even) e normalizza -0.0 -> +0.0
        for v in &mut self.vertices {
            let fx = (v.x as f32) as f64;
            let fy = (v.y as f32) as f64;
            let fz = (v.z as f32) as f64;
            v.x = if fx == 0.0 { 0.0 } else { fx };
            v.y = if fy == 0.0 { 0.0 } else { fy };
            v.z = if fz == 0.0 { 0.0 } else { fz };
        }

        // 2. Fondi vertici coincidenti (bit-esatti dopo quantizzazione f32)
        let mut unique_map: HashMap<[u64; 3], u32> = HashMap::with_capacity(self.vertices.len());
        let mut remap = vec![0u32; self.vertices.len()];
        const SEPARATION: f64 = 2e-6;
        let mut near: HashMap<[i64; 3], Vec<Vec3>> = HashMap::new();
        let mut dedup_verts = Vec::with_capacity(self.vertices.len());

        for (idx, &v) in self.vertices.iter().enumerate() {
            let mut v = v;
            // Ripiego conservativo: la topologia in ingresso e' gia' chiusa, quindi i vertici
            // piu' vicini della saldatura del cancello (1e-6 mm) si separano, non si fondono.
            if !repair {
                let cell = |p: Vec3| [p.x, p.y, p.z].map(|c| (c / SEPARATION).floor() as i64);
                while {
                    let [x, y, z] = cell(v);
                    (-1..=1).any(|dx| {
                        (-1..=1).any(|dy| {
                            (-1..=1).any(|dz| {
                                near.get(&[x + dx, y + dy, z + dz]).is_some_and(|l| {
                                    l.iter().any(|&q: &Vec3| q.sub(v).length() < SEPARATION)
                                })
                            })
                        })
                    })
                } {
                    let moved = (v.x + SEPARATION) as f32;
                    v.x = f64::from(moved.max((v.x as f32).next_up()));
                }
                near.entry(cell(v)).or_default().push(v);
            }
            let key = [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()];
            if let Some(&new_idx) = unique_map.get(&key) {
                remap[idx] = new_idx;
            } else {
                let new_idx = dedup_verts.len() as u32;
                dedup_verts.push(v);
                unique_map.insert(key, new_idx);
                remap[idx] = new_idx;
            }
        }

        // 3. Ordina vertici per (z, y, x) e aggiorna la mappa degli indici
        let mut order: Vec<u32> = (0..dedup_verts.len() as u32).collect();
        order.sort_by(|&a, &b| {
            let va = dedup_verts[a as usize];
            let vb = dedup_verts[b as usize];
            va.z.total_cmp(&vb.z)
                .then_with(|| va.y.total_cmp(&vb.y))
                .then_with(|| va.x.total_cmp(&vb.x))
        });

        let mut sorted_verts = Vec::with_capacity(order.len());
        let mut old_to_sorted = vec![0u32; order.len()];
        for (new_pos, &old_idx) in order.iter().enumerate() {
            sorted_verts.push(dedup_verts[old_idx as usize]);
            old_to_sorted[old_idx as usize] = new_pos as u32;
        }

        // 4. Riscrivi triangoli (con regione), scarta degeneri, ruota ciclicamente
        let colored = self.has_regions();
        let mut raw: Vec<([u32; 3], u32)> = Vec::with_capacity(self.triangles.len());
        for (ti, &[i0, i1, i2]) in self.triangles.iter().enumerate() {
            let a = old_to_sorted[remap[i0 as usize] as usize];
            let b = old_to_sorted[remap[i1 as usize] as usize];
            let c = old_to_sorted[remap[i2 as usize] as usize];
            if a == b || b == c || c == a {
                continue;
            }
            let va = sorted_verts[a as usize];
            let vb = sorted_verts[b as usize];
            let vc = sorted_verts[c as usize];
            if vb.sub(va).cross(vc.sub(va)).length() < 2e-12 {
                continue;
            }
            let tri = if a < b && a < c {
                [a, b, c]
            } else if b < c {
                [b, c, a]
            } else {
                [c, a, b]
            };
            raw.push((tri, if colored { self.region_of(ti) } else { 0 }));
        }
        // ordine totale (triangolo, regione): a parita' di triangolo vince la regione minore
        raw.sort_unstable();
        raw.dedup_by_key(|t| t.0);

        // 5. Rimuovi coppie di facce opposte coincidenti residue dal BSP
        let face_set: HashSet<[u32; 3]> = raw.iter().map(|t| t.0).collect();
        let clean: Vec<([u32; 3], u32)> = raw
            .into_iter()
            .filter(|(t, _)| !face_set.contains(&[t[0], t[2], t[1]]))
            .collect();

        self.vertices = sorted_verts;
        self.triangles = clean.iter().map(|t| t.0).collect();
        self.regions = if colored {
            clean.iter().map(|t| t.1).collect()
        } else {
            Vec::new()
        };

        // 6. Riparazione finale. Le regioni si ripristinano per triangolo; i triangoli
        // creati o rimappati dalla riparazione ricevono la regione 0.
        if !repair {
            return;
        }
        if colored {
            let table: HashMap<[u32; 3], u32> = self
                .triangles
                .iter()
                .copied()
                .zip(self.regions.iter().copied())
                .collect();
            self.regions.clear();
            self.repair_after_quantization();
            self.regions = self
                .triangles
                .iter()
                .map(|t| table.get(t).copied().unwrap_or(0))
                .collect();
            if !self.has_regions() {
                self.regions.clear();
            }
        } else {
            self.repair_after_quantization();
        }
    }
    /// Posa di default per una `part` (§13.1): `z_min = 0` e centro XY del bbox in `(0, 0)`.
    pub fn place_on_bed_centered(&mut self) {
        if self.vertices.is_empty() {
            return;
        }
        let box3 = self.aabb();
        let dx = -(box3.min.x + box3.max.x) * 0.5;
        let dy = -(box3.min.y + box3.max.y) * 0.5;
        let dz = -box3.min.z;
        for v in &mut self.vertices {
            v.x += dx;
            v.y += dy;
            v.z += dz;
        }
    }
}

/// Passate massime di `Mesh::refine` (ogni passata dimezza al meglio gli spigoli lunghi).
const REFINE_MAX_PASSES: usize = 32;

impl Mesh {
    /// Suddivide gli spigoli piu' lunghi di `max_edge` mm nel punto medio esatto (M-31a).
    /// Conforme (il punto medio e' condiviso fra i triangoli adiacenti), deterministica,
    /// geometricamente un'identita'. Ogni triangolo figlio eredita la regione del padre.
    pub fn refine(&mut self, max_edge: f64, max_triangles: usize) -> Result<(), String> {
        if !(max_edge.is_finite() && max_edge > 0.0) {
            return Err("`max_edge` must be finite and > 0".to_string());
        }
        for _ in 0..REFINE_MAX_PASSES {
            if !self.refine_pass(max_edge, max_triangles)? {
                return Ok(());
            }
        }
        Err("`max_edge` is too small: refinement did not converge".to_string())
    }

    fn refine_pass(&mut self, max_edge: f64, max_triangles: usize) -> Result<bool, String> {
        let colored = self.has_regions();
        let limit2 = max_edge * max_edge;
        let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
        let mut verts = self.vertices.clone();
        let mut tris: Vec<[u32; 3]> = Vec::with_capacity(self.triangles.len());
        let mut regs: Vec<u32> = Vec::new();
        let mut changed = false;
        for (ti, &t) in self.triangles.iter().enumerate() {
            let mut split = [false; 3];
            for k in 0..3 {
                let a = self.vertices[t[k] as usize];
                let b = self.vertices[t[(k + 1) % 3] as usize];
                let d = b.sub(a);
                split[k] = d.dot(d) > limit2;
            }
            let n = split.iter().filter(|s| **s).count();
            let region = self.region_of(ti);
            if n == 0 {
                tris.push(t);
                if colored {
                    regs.push(region);
                }
                continue;
            }
            changed = true;
            let mut m = [0u32; 3];
            for k in 0..3 {
                if split[k] {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let key = (a.min(b), a.max(b));
                    m[k] = *mids.entry(key).or_insert_with(|| {
                        let pa = self.vertices[a as usize];
                        let pb = self.vertices[b as usize];
                        verts.push(pa.add(pb).scale(0.5));
                        (verts.len() - 1) as u32
                    });
                }
            }
            let out: Vec<[u32; 3]> = match n {
                3 => {
                    let (a, b, c) = (t[0], t[1], t[2]);
                    vec![
                        [a, m[0], m[2]],
                        [m[0], b, m[1]],
                        [m[2], m[1], c],
                        [m[0], m[1], m[2]],
                    ]
                }
                1 => {
                    let k = (0..3).find(|&k| split[k]).unwrap_or(0);
                    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    vec![[a, m[k], c], [m[k], b, c]]
                }
                _ => {
                    // due spigoli divisi: ruota in modo che quello intero sia in coda
                    let k = (0..3).find(|&k| !split[k]).unwrap_or(0);
                    let kk = (k + 1) % 3;
                    let (a, b, c) = (t[kk], t[(kk + 1) % 3], t[(kk + 2) % 3]);
                    let (mab, mbc) = (m[kk], m[(kk + 1) % 3]);
                    let pa = verts[a as usize];
                    let pc = verts[c as usize];
                    let pab = verts[mab as usize];
                    let pbc = verts[mbc as usize];
                    let d1 = pbc.sub(pa);
                    let d2 = pc.sub(pab);
                    let mut v = vec![[mab, b, mbc]];
                    if d1.dot(d1) <= d2.dot(d2) {
                        v.push([a, mab, mbc]);
                        v.push([a, mbc, c]);
                    } else {
                        v.push([a, mab, c]);
                        v.push([mab, mbc, c]);
                    }
                    v
                }
            };
            for o in out {
                tris.push(o);
                if colored {
                    regs.push(region);
                }
            }
            if tris.len() > max_triangles {
                return Err(format!(
                    "refinement exceeds the limit of {max_triangles} triangles: raise `max_edge`"
                ));
            }
        }
        if changed {
            self.vertices = verts;
            self.triangles = tris;
            self.regions = regs;
        }
        Ok(changed)
    }
}

/// Peso dei piani di vincolo sui bordi (bordo aperto o confine fra regioni) nel QEM.
const QEM_BORDER_WEIGHT: f64 = 100.0;

impl Mesh {
    /// Smoothing deterministico (M-31b): `iterations` passate, vertici coincidenti mossi
    /// insieme, vicini ordinati. Con `taubin` ogni passata Laplaciana (`lambda`) e' seguita da
    /// una di compensazione con `mu = 1 / (0.1 - 1 / lambda)`. Con `preserve_edges` i vertici
    /// su spigoli con angolo diedro > `angle` (radianti) e sui bordi aperti restano fermi.
    /// Topologia e regioni invariate.
    pub fn smooth(
        &mut self,
        iterations: u32,
        lambda: f64,
        taubin: bool,
        preserve_edges: bool,
        angle: f64,
    ) -> Result<(), String> {
        if !(lambda.is_finite() && lambda > 0.0 && lambda <= 1.0) {
            return Err("`lambda` must be in (0, 1]".to_string());
        }
        if !(angle.is_finite() && (0.0..=std::f64::consts::PI).contains(&angle)) {
            return Err("`angle` must be in [0, 180] degrees".to_string());
        }
        let n = self.vertices.len();
        let mut canon: Vec<u32> = Vec::with_capacity(n);
        let mut seen: HashMap<[u64; 3], u32> = HashMap::new();
        for (i, v) in self.vertices.iter().enumerate() {
            let key = [
                (v.x + 0.0).to_bits(),
                (v.y + 0.0).to_bits(),
                (v.z + 0.0).to_bits(),
            ];
            canon.push(*seen.entry(key).or_insert(i as u32));
        }
        let mut nbrs: Vec<Vec<u32>> = vec![Vec::new(); n];
        for t in &self.triangles {
            for k in 0..3 {
                let a = canon[t[k] as usize];
                let b = canon[t[(k + 1) % 3] as usize];
                if a != b {
                    nbrs[a as usize].push(b);
                    nbrs[b as usize].push(a);
                }
            }
        }
        for l in &mut nbrs {
            l.sort_unstable();
            l.dedup();
        }

        // Vertici da non muovere: estremi di spigoli vivi o aperti (solo flag: l'ordine
        // di iterazione della mappa non influisce sul risultato).
        let mut fixed = vec![false; n];
        if preserve_edges {
            let cos_t = angle.cos();
            let mut edges: HashMap<(u32, u32), Vec<Vec3>> = HashMap::new();
            for t in &self.triangles {
                let c = [
                    canon[t[0] as usize],
                    canon[t[1] as usize],
                    canon[t[2] as usize],
                ];
                if c[0] == c[1] || c[1] == c[2] || c[2] == c[0] {
                    continue;
                }
                let nrm = self.triangle_normal(*t);
                for k in 0..3 {
                    let (a, b) = (c[k], c[(k + 1) % 3]);
                    edges.entry((a.min(b), a.max(b))).or_default().push(nrm);
                }
            }
            for (&(a, b), ns) in &edges {
                let sharp = ns.len() != 2
                    || (ns[0].length() > 0.0 && ns[1].length() > 0.0 && ns[0].dot(ns[1]) < cos_t);
                if sharp {
                    fixed[a as usize] = true;
                    fixed[b as usize] = true;
                }
            }
        }

        let weights = [lambda, 1.0 / (0.1 - 1.0 / lambda)];
        let steps: &[f64] = if taubin { &weights[..] } else { &weights[..1] };
        let mut pos = self.vertices.clone();
        let mut next = pos.clone();
        for _ in 0..iterations {
            for &w in steps {
                for i in 0..n {
                    if canon[i] as usize != i {
                        continue;
                    }
                    let list = &nbrs[i];
                    if fixed[i] || list.is_empty() {
                        next[i] = pos[i];
                        continue;
                    }
                    let mut sum = Vec3::new(0.0, 0.0, 0.0);
                    for &j in list {
                        sum = sum.add(pos[j as usize]);
                    }
                    let avg = sum.scale(1.0 / list.len() as f64);
                    next[i] = pos[i].add(avg.sub(pos[i]).scale(w));
                }
                for i in 0..n {
                    let c = canon[i] as usize;
                    if c != i {
                        next[i] = next[c];
                    }
                }
                std::mem::swap(&mut pos, &mut next);
            }
        }
        self.vertices = pos;
        Ok(())
    }

    /// Semplificazione per edge-collapse con quadriche (Garland-Heckbert), deterministica.
    /// `tolerance` (mm) e' l'errore massimo: si collassa finche' la distanza quadratica dai
    /// piani adiacenti resta <= `tolerance`². Bordi aperti e confini fra regioni sono
    /// vincolati da piani pesati; le regioni dei triangoli superstiti sono conservate.
    /// Errore se il risultato non e' un solido valido con volume positivo.
    pub fn simplify(&mut self, tolerance: f64) -> Result<(), String> {
        if !(tolerance.is_finite() && tolerance > 0.0) {
            return Err("`tolerance` must be finite and > 0".to_string());
        }
        let n = self.vertices.len();
        let mut canon: Vec<u32> = Vec::with_capacity(n);
        let mut seen: HashMap<[u64; 3], u32> = HashMap::new();
        for (i, v) in self.vertices.iter().enumerate() {
            let key = [
                (v.x + 0.0).to_bits(),
                (v.y + 0.0).to_bits(),
                (v.z + 0.0).to_bits(),
            ];
            canon.push(*seen.entry(key).or_insert(i as u32));
        }
        let colored = self.has_regions();
        let mut tris: Vec<[u32; 3]> = Vec::with_capacity(self.triangles.len());
        let mut regs: Vec<u32> = Vec::new();
        for (ti, t) in self.triangles.iter().enumerate() {
            let c = [
                canon[t[0] as usize],
                canon[t[1] as usize],
                canon[t[2] as usize],
            ];
            if c[0] == c[1] || c[1] == c[2] || c[2] == c[0] {
                continue;
            }
            tris.push(c);
            if colored {
                regs.push(self.region_of(ti));
            }
        }
        if tris.is_empty() {
            return Err("everything collapsed".to_string());
        }

        let mut q = Qem::new(self.vertices.clone(), tris, &regs);
        q.run(tolerance * tolerance);

        // Compattazione: vertici nell'ordine di prima comparsa.
        let mut used = vec![u32::MAX; n];
        let mut verts: Vec<Vec3> = Vec::new();
        let mut tris_out: Vec<[u32; 3]> = Vec::new();
        let mut regs_out: Vec<u32> = Vec::new();
        for (ti, t) in q.tris.iter().enumerate() {
            if !q.alive_t[ti] {
                continue;
            }
            let mut o = [0u32; 3];
            for k in 0..3 {
                let old = t[k] as usize;
                if used[old] == u32::MAX {
                    used[old] = verts.len() as u32;
                    verts.push(q.pos[old]);
                }
                o[k] = used[old];
            }
            tris_out.push(o);
            if colored {
                regs_out.push(regs[ti]);
            }
        }
        if tris_out.is_empty() {
            return Err("everything collapsed".to_string());
        }
        let mut out = Mesh::new(verts, tris_out);
        out.regions = regs_out;
        out.region_names = self.region_names.clone();
        if !out.check_manifold().is_valid_solid() || out.signed_volume_mm3() <= 0.0 {
            return Err("simplified mesh is not a valid solid".to_string());
        }
        *self = out;
        Ok(())
    }
}

/// Quadrica simmetrica 4x4 in forma compatta (10 coefficienti).
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn from_plane(n: Vec3, d: f64, w: f64) -> Self {
        let (a, b, c) = (n.x, n.y, n.z);
        Quadric([
            a * a * w,
            a * b * w,
            a * c * w,
            a * d * w,
            b * b * w,
            b * c * w,
            b * d * w,
            c * c * w,
            c * d * w,
            d * d * w,
        ])
    }

    fn add(self, o: Self) -> Self {
        let mut r = [0.0; 10];
        for (i, x) in r.iter_mut().enumerate() {
            *x = self.0[i] + o.0[i];
        }
        Quadric(r)
    }

    fn eval(&self, p: Vec3) -> f64 {
        let q = &self.0;
        let (x, y, z) = (p.x, p.y, p.z);
        q[0] * x * x
            + 2.0 * q[1] * x * y
            + 2.0 * q[2] * x * z
            + 2.0 * q[3] * x
            + q[4] * y * y
            + 2.0 * q[5] * y * z
            + 2.0 * q[6] * y
            + q[7] * z * z
            + 2.0 * q[8] * z
            + q[9]
    }

    /// Minimo della forma quadratica (None se il sistema e' mal condizionato).
    fn optimal(&self) -> Option<Vec3> {
        let q = &self.0;
        let det3 = |m: [[f64; 3]; 3]| {
            m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
                - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
                + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
        };
        let a = [[q[0], q[1], q[2]], [q[1], q[4], q[5]], [q[2], q[5], q[7]]];
        let b = [-q[3], -q[6], -q[8]];
        let scale = (q[0] + q[4] + q[7]) / 3.0;
        let det = det3(a);
        if scale.is_nan() || scale <= 0.0 || det.abs() < 1e-9 * scale * scale * scale {
            return None;
        }
        let col = |c: usize| {
            let mut m = a;
            for r in 0..3 {
                m[r][c] = b[r];
            }
            det3(m) / det
        };
        let p = Vec3::new(col(0), col(1), col(2));
        (p.x.is_finite() && p.y.is_finite() && p.z.is_finite()).then_some(p)
    }
}

fn qem_normal(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    b.sub(a).cross(c.sub(a)).normalize()
}

/// Stato dell'edge-collapse: tutto indicizzato per vertice/triangolo, nessuna iterazione
/// su mappe hash dopo l'inizializzazione (risultato deterministico).
struct Qem {
    pos: Vec<Vec3>,
    quad: Vec<Quadric>,
    tris: Vec<[u32; 3]>,
    alive_t: Vec<bool>,
    vt: Vec<Vec<u32>>,
    alive_v: Vec<bool>,
    ver: Vec<u32>,
    alive_count: usize,
}

type QemHeap = BinaryHeap<Reverse<(u64, u32, u32, u32, u32)>>;

impl Qem {
    fn new(pos: Vec<Vec3>, tris: Vec<[u32; 3]>, regs: &[u32]) -> Self {
        let n = pos.len();
        let mut quad = vec![Quadric::default(); n];
        let mut vt: Vec<Vec<u32>> = vec![Vec::new(); n];
        let mut alive_v = vec![false; n];
        let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for (ti, t) in tris.iter().enumerate() {
            let nrm = qem_normal(pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
            if nrm.length() > 0.0 {
                let d = -nrm.dot(pos[t[0] as usize]);
                let p = Quadric::from_plane(nrm, d, 1.0);
                for &v in t {
                    quad[v as usize] = quad[v as usize].add(p);
                }
            }
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                edges.entry((a.min(b), a.max(b))).or_default().push(ti);
                vt[t[k] as usize].push(ti as u32);
                alive_v[t[k] as usize] = true;
            }
        }
        for l in &mut vt {
            l.sort_unstable();
            l.dedup();
        }
        // Vincoli di bordo: piani perpendicolari alla faccia lungo lo spigolo.
        let mut keys: Vec<(u32, u32)> = edges.keys().copied().collect();
        keys.sort_unstable();
        for key in keys {
            let list = &edges[&key];
            let border = list.len() != 2 || (!regs.is_empty() && regs[list[0]] != regs[list[1]]);
            if !border {
                continue;
            }
            let (a, b) = key;
            let (pa, pb) = (pos[a as usize], pos[b as usize]);
            let ed = pb.sub(pa).normalize();
            for &ti in list {
                let t = tris[ti];
                let nf = qem_normal(pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
                let pn = ed.cross(nf).normalize();
                if pn.length() == 0.0 {
                    continue;
                }
                let p = Quadric::from_plane(pn, -pn.dot(pa), QEM_BORDER_WEIGHT);
                quad[a as usize] = quad[a as usize].add(p);
                quad[b as usize] = quad[b as usize].add(p);
            }
        }
        let count = tris.len();
        Self {
            pos,
            quad,
            alive_t: vec![true; count],
            tris,
            vt,
            alive_v,
            ver: vec![0; n],
            alive_count: count,
        }
    }

    fn neighbors(&self, v: u32) -> Vec<u32> {
        let mut out = Vec::new();
        for &ti in &self.vt[v as usize] {
            if !self.alive_t[ti as usize] {
                continue;
            }
            for &x in &self.tris[ti as usize] {
                if x != v {
                    out.push(x);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    fn shared(&self, a: u32, b: u32) -> Vec<u32> {
        self.vt[a as usize]
            .iter()
            .copied()
            .filter(|&ti| self.alive_t[ti as usize] && self.tris[ti as usize].contains(&b))
            .collect()
    }

    fn target(&self, a: u32, b: u32) -> (f64, Vec3) {
        let q = self.quad[a as usize].add(self.quad[b as usize]);
        let (pa, pb) = (self.pos[a as usize], self.pos[b as usize]);
        let mid = pa.add(pb).scale(0.5);
        let mut best = (q.eval(pa), pa);
        for p in [pb, mid] {
            let c = q.eval(p);
            if c < best.0 {
                best = (c, p);
            }
        }
        if let Some(o) = q.optimal()
            && o.sub(mid).length() <= pb.sub(pa).length()
        {
            let c = q.eval(o);
            if c < best.0 {
                best = (c, o);
            }
        }
        (best.0.max(0.0), best.1)
    }

    fn can_collapse(&self, a: u32, b: u32, p: Vec3) -> bool {
        let shared = self.shared(a, b);
        let s = shared.len();
        if s == 0 || s > 2 {
            return false;
        }
        // condizione di link: i vicini comuni sono solo i vertici opposti ai triangoli condivisi
        let (na, nb) = (self.neighbors(a), self.neighbors(b));
        let common = na
            .iter()
            .filter(|x| **x != b && nb.binary_search(x).is_ok())
            .count();
        if common != s {
            return false;
        }
        // nessun triangolo adiacente si ribalta o degenera
        for (v, other) in [(a, b), (b, a)] {
            for &ti in &self.vt[v as usize] {
                let t = self.tris[ti as usize];
                if !self.alive_t[ti as usize] || t.contains(&other) {
                    continue;
                }
                let old = [
                    self.pos[t[0] as usize],
                    self.pos[t[1] as usize],
                    self.pos[t[2] as usize],
                ];
                let mut new = old;
                for k in 0..3 {
                    if t[k] == v {
                        new[k] = p;
                    }
                }
                let n0 = qem_normal(old[0], old[1], old[2]);
                if n0.length() == 0.0 {
                    continue;
                }
                let n1 = qem_normal(new[0], new[1], new[2]);
                if n1.length() == 0.0 || n0.dot(n1) < 0.2 {
                    return false;
                }
            }
        }
        true
    }

    fn collapse(&mut self, a: u32, b: u32, p: Vec3) {
        self.pos[a as usize] = p;
        self.quad[a as usize] = self.quad[a as usize].add(self.quad[b as usize]);
        self.alive_v[b as usize] = false;
        let list = std::mem::take(&mut self.vt[b as usize]);
        for ti in list {
            if !self.alive_t[ti as usize] {
                continue;
            }
            if self.tris[ti as usize].contains(&a) {
                self.alive_t[ti as usize] = false;
                self.alive_count -= 1;
            } else {
                for x in self.tris[ti as usize].iter_mut() {
                    if *x == b {
                        *x = a;
                    }
                }
                self.vt[a as usize].push(ti);
            }
        }
        let alive = &self.alive_t;
        self.vt[a as usize].retain(|&ti| alive[ti as usize]);
        self.vt[a as usize].sort_unstable();
        self.vt[a as usize].dedup();
        self.ver[a as usize] += 1;
    }

    fn push(&self, heap: &mut QemHeap, a: u32, b: u32, tol2: f64) {
        let (a, b) = (a.min(b), a.max(b));
        let (c, _) = self.target(a, b);
        if c <= tol2 {
            heap.push(Reverse((
                c.to_bits(),
                a,
                b,
                self.ver[a as usize],
                self.ver[b as usize],
            )));
        }
    }

    fn run(&mut self, tol2: f64) {
        let mut heap: QemHeap = BinaryHeap::new();
        for a in 0..self.pos.len() as u32 {
            if !self.alive_v[a as usize] {
                continue;
            }
            for b in self.neighbors(a) {
                if b > a {
                    self.push(&mut heap, a, b, tol2);
                }
            }
        }
        while let Some(Reverse((_, a, b, va, vb))) = heap.pop() {
            if !self.alive_v[a as usize]
                || !self.alive_v[b as usize]
                || self.ver[a as usize] != va
                || self.ver[b as usize] != vb
            {
                continue;
            }
            if self.alive_count <= 4 {
                break;
            }
            let (cost, p) = self.target(a, b);
            if cost > tol2 || !self.can_collapse(a, b, p) {
                continue;
            }
            self.collapse(a, b, p);
            for nb in self.neighbors(a) {
                self.push(&mut heap, a, nb, tol2);
            }
        }
    }
}

#[cfg(test)]
mod refine_tests {
    use super::*;

    fn cube() -> Mesh {
        let v = |x, y, z| Vec3::new(x, y, z);
        Mesh::new(
            vec![
                v(0.0, 0.0, 0.0),
                v(1.0, 0.0, 0.0),
                v(1.0, 1.0, 0.0),
                v(0.0, 1.0, 0.0),
                v(0.0, 0.0, 1.0),
                v(1.0, 0.0, 1.0),
                v(1.0, 1.0, 1.0),
                v(0.0, 1.0, 1.0),
            ],
            vec![
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [3, 7, 6],
                [3, 6, 2],
                [0, 4, 7],
                [0, 7, 3],
                [1, 2, 6],
                [1, 6, 5],
            ],
        )
    }

    fn longest_edge(m: &Mesh) -> f64 {
        let mut best = 0.0_f64;
        for t in &m.triangles {
            for k in 0..3 {
                let a = m.vertices[t[k] as usize];
                let b = m.vertices[t[(k + 1) % 3] as usize];
                best = best.max(b.sub(a).length());
            }
        }
        best
    }

    #[test]
    fn refine_keeps_volume_and_validity() {
        let mut m = cube();
        assert!(m.check_manifold().is_valid_solid());
        let v0 = m.signed_volume_mm3();
        m.refine(0.3, 1_000_000).unwrap();
        assert!(m.triangles.len() > 12);
        assert!(m.check_manifold().is_valid_solid());
        assert!((m.signed_volume_mm3() - v0).abs() < 1e-9);
        assert!(longest_edge(&m) <= 0.3 * (1.0 + 1e-9));
    }

    #[test]
    fn refine_is_deterministic() {
        let mut a = cube();
        let mut b = cube();
        a.refine(0.4, 1_000_000).unwrap();
        b.refine(0.4, 1_000_000).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn refine_is_a_no_op_when_edges_are_short() {
        let mut m = cube();
        let before = m.clone();
        m.refine(10.0, 1_000_000).unwrap();
        assert_eq!(m, before);
    }

    #[test]
    fn refine_inherits_regions() {
        let mut m = cube();
        m.regions = (0..12).map(|i| if i < 2 { 7 } else { 9 }).collect();
        m.refine(0.5, 1_000_000).unwrap();
        assert_eq!(m.regions.len(), m.triangles.len());
        assert!(m.regions.iter().all(|&r| r == 7 || r == 9));
        let area7 = m.area_of_region(7);
        assert!((area7 - 1.0).abs() < 1e-9, "{area7}");
    }

    #[test]
    fn refine_reports_limits() {
        let mut m = cube();
        assert!(m.refine(0.01, 100).unwrap_err().contains("limit"));
        let mut m = cube();
        assert!(m.refine(0.0, 100).is_err());
        assert!(m.refine(f64::NAN, 100).is_err());
    }

    #[test]
    fn smooth_preserve_edges_keeps_cube_edges_fixed() {
        let mut m = cube();
        m.refine(0.3, 1_000_000).unwrap();
        let before = m.aabb();
        m.smooth(5, 0.5, false, true, 30f64.to_radians()).unwrap();
        let after = m.aabb();
        assert!(after.max.sub(before.max).length() < 1e-9);
        assert!(after.min.sub(before.min).length() < 1e-9);

        let mut free = cube();
        free.refine(0.3, 1_000_000).unwrap();
        free.smooth(5, 0.5, false, false, 0.0).unwrap();
        let fa = free.aabb();
        assert!(fa.max.sub(before.max).length() > 1e-3);

        assert!(m.smooth(1, 0.5, false, true, -1.0).is_err());
    }

    #[test]
    fn simplify_reduces_flat_refined_cube_and_keeps_regions() {
        let build = || {
            let mut m = cube();
            m.regions = (0..12).map(|i| if i < 2 { 7 } else { 9 }).collect();
            m.refine(0.25, 1_000_000).unwrap();
            m
        };
        let mut m = build();
        let n0 = m.triangles.len();
        m.simplify(0.01).unwrap();
        assert!(m.triangles.len() < n0);
        assert!(m.check_manifold().is_valid_solid());
        assert!((m.signed_volume_mm3() - 1.0).abs() < 1e-6);
        assert_eq!(m.regions.len(), m.triangles.len());
        assert!((m.area_of_region(7) - 1.0).abs() < 1e-6);
        let mut again = build();
        again.simplify(0.01).unwrap();
        assert_eq!(m, again);
    }

    #[test]
    fn volume_of_region_sums_to_total() {
        let mut m = cube();
        m.regions = (0..12).map(|i| if i < 2 { 7 } else { 9 }).collect();
        let s = m.volume_of_region(7) + m.volume_of_region(9);
        assert!((s - 1.0).abs() < 1e-9, "{s}");
    }

    #[test]
    fn region_names_roundtrip_and_append() {
        let mut a = cube();
        a.set_region_name(9, "nylon");
        a.set_region_name(7, "pla");
        assert_eq!(a.name_of_region(7), Some("pla"));
        assert_eq!(a.region_names[0].0, 7);
        let mut b = cube();
        b.set_region_name(9, "altro");
        b.set_region_name(11, "tpu");
        a.append(&b);
        assert_eq!(a.name_of_region(9), Some("nylon"));
        assert_eq!(a.name_of_region(11), Some("tpu"));
    }
}
