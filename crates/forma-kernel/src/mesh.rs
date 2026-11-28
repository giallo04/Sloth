//! Rappresentazione mesh triangolare e metriche topologiche/geometriche (M-07).

use forma_ir::Mat4;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifoldCheck {
    pub is_closed_manifold: bool,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    /// Volume con segno > 0: le normali puntano verso l'esterno.
    pub is_outward_oriented: bool,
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
        for (&(u, v), &count) in &directed_edges {
            if count > 1 {
                non_manifold_edges += 1;
            }
            if !directed_edges.contains_key(&(v, u)) {
                boundary_edges += 1;
            }
        }
        ManifoldCheck {
            is_closed_manifold: !self.triangles.is_empty()
                && boundary_edges == 0
                && non_manifold_edges == 0,
            boundary_edges,
            non_manifold_edges,
            is_outward_oriented: self.signed_volume_mm3() > 0.0,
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
            let mut directed: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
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
            let mut open_edges: HashSet<(u32, u32)> = HashSet::new();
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

        // 0. Salda e cuci T-junction in precisione f64 prima della quantizzazione f32
        self.weld_vertices(1e-5);
        self.stitch_t_junctions(2e-4);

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
        let mut dedup_verts = Vec::with_capacity(self.vertices.len());

        for (idx, &v) in self.vertices.iter().enumerate() {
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
