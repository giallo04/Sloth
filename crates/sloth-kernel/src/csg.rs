// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Operazioni booleane CSG 3D (BSP bilanciato + filtro AABB per-componente) e Convex Hull 3D (M-07).

use crate::mesh::{Aabb, Mesh, Vec3};
use std::collections::HashMap;

const EPS: f64 = 1e-5;

/// Contatori deterministici del lavoro CSG (thread-local: nessun lock, nessuna interferenza
/// tra job paralleli). Non dipendono dal tempo, quindi sono adatti ai test di regressione.
pub mod counters {
    use std::cell::Cell;

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct CsgCounters {
        /// Booleane che hanno eseguito davvero il BSP (union/difference/intersection).
        pub booleans: u64,
        /// Booleane risolte con un early-return (AABB disgiunti, operando vuoto).
        pub boolean_noops: u64,
        /// Tagli scartati perché il loro AABB non tocca la base.
        pub cutters_skipped: u64,
        /// Test poligono-contro-piano nel BSP (build, clip, scelta del piano).
        pub plane_tests: u64,
        /// Poligoni entrati nel BSP dopo il filtro per regioni.
        pub bsp_polygons: u64,
        /// Poligoni coplanari al piano di split (candidato per i bordi aperti del BSP).
        pub coplanar_hits: u64,
    }

    impl CsgCounters {
        pub fn since(self, before: CsgCounters) -> CsgCounters {
            CsgCounters {
                booleans: self.booleans - before.booleans,
                boolean_noops: self.boolean_noops - before.boolean_noops,
                cutters_skipped: self.cutters_skipped - before.cutters_skipped,
                plane_tests: self.plane_tests - before.plane_tests,
                bsp_polygons: self.bsp_polygons - before.bsp_polygons,
                coplanar_hits: self.coplanar_hits - before.coplanar_hits,
            }
        }
        pub fn accumulate(&mut self, d: CsgCounters) {
            self.booleans += d.booleans;
            self.boolean_noops += d.boolean_noops;
            self.cutters_skipped += d.cutters_skipped;
            self.plane_tests += d.plane_tests;
            self.bsp_polygons += d.bsp_polygons;
            self.coplanar_hits += d.coplanar_hits;
        }
    }

    thread_local! {
        static C: Cell<CsgCounters> = const { Cell::new(CsgCounters {
            booleans: 0, boolean_noops: 0, cutters_skipped: 0, plane_tests: 0, bsp_polygons: 0, coplanar_hits: 0,
        }) };
    }

    pub fn snapshot() -> CsgCounters {
        C.with(Cell::get)
    }

    pub(crate) fn bump(f: impl FnOnce(&mut CsgCounters)) {
        C.with(|c| {
            let mut v = c.get();
            f(&mut v);
            c.set(v);
        });
    }
}

/// Indice spaziale statico su un piccolo insieme di regioni (BVH con split mediano sull'asse
/// più lungo, tie-break per indice: costruzione deterministica). `any_intersects` risponde
/// esattamente come `regions.iter().any(|r| r.intersects(q))`, ma in O(log k) invece di O(k).
struct RegionIndex {
    boxes: Vec<Aabb>,
    nodes: Vec<BvhNode>,
}

struct BvhNode {
    bbox: Aabb,
    /// Foglia: `left == u32::MAX`, `start..start+count` indicizza `order`.
    left: u32,
    right: u32,
    start: u32,
    count: u32,
}

impl RegionIndex {
    const LEAF: usize = 4;

    fn new(regions: &[Aabb]) -> Self {
        let mut idx = Self {
            boxes: regions.to_vec(),
            nodes: Vec::new(),
        };
        if !regions.is_empty() {
            let mut order: Vec<u32> = (0..regions.len() as u32).collect();
            idx.build(&mut order, 0);
            // riordina i box secondo `order` finale: le foglie puntano a posizioni contigue
            let reordered: Vec<Aabb> = order.iter().map(|&i| regions[i as usize]).collect();
            idx.boxes = reordered;
        }
        idx
    }

    fn build(&mut self, order: &mut [u32], offset: usize) -> u32 {
        let slice_boxes: Vec<Aabb> = order.iter().map(|&i| self.boxes[i as usize]).collect();
        let mut bbox = slice_boxes[0];
        for b in &slice_boxes[1..] {
            bbox = crate::bounds::union_aabb(&bbox, b);
        }
        let me = self.nodes.len() as u32;
        if order.len() <= Self::LEAF {
            self.nodes.push(BvhNode {
                bbox,
                left: u32::MAX,
                right: u32::MAX,
                start: offset as u32,
                count: order.len() as u32,
            });
            return me;
        }
        self.nodes.push(BvhNode {
            bbox,
            left: 0,
            right: 0,
            start: 0,
            count: 0,
        });
        let ext = bbox.size();
        let axis = if ext.x >= ext.y && ext.x >= ext.z {
            0
        } else if ext.y >= ext.z {
            1
        } else {
            2
        };
        let key = |b: &Aabb| match axis {
            0 => b.min.x + b.max.x,
            1 => b.min.y + b.max.y,
            _ => b.min.z + b.max.z,
        };
        let boxes = self.boxes.clone();
        order.sort_by(|&a, &b| {
            key(&boxes[a as usize])
                .total_cmp(&key(&boxes[b as usize]))
                .then(a.cmp(&b))
        });
        let mid = order.len() / 2;
        let (lo, hi) = order.split_at_mut(mid);
        let l = self.build(lo, offset);
        let r = self.build(hi, offset + mid);
        self.nodes[me as usize].left = l;
        self.nodes[me as usize].right = r;
        me
    }

    fn any_intersects(&self, q: &Aabb) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let mut stack = [0u32; 64];
        let mut sp = 1usize;
        while sp > 0 {
            sp -= 1;
            let n = &self.nodes[stack[sp] as usize];
            if !n.bbox.intersects(q) {
                continue;
            }
            if n.left == u32::MAX {
                let (s, c) = (n.start as usize, n.count as usize);
                if self.boxes[s..s + c].iter().any(|b| b.intersects(q)) {
                    return true;
                }
            } else {
                stack[sp] = n.left;
                stack[sp + 1] = n.right;
                sp += 2;
            }
        }
        false
    }
}

#[derive(Debug, Clone)]
struct Plane {
    normal: Vec3,
    w: f64,
}

impl Plane {
    fn from_points(a: Vec3, b: Vec3, c: Vec3) -> Option<Self> {
        let n = b.sub(a).cross(c.sub(a));
        let len = n.length();
        if len < 1e-12 {
            return None;
        }
        let normal = n.scale(1.0 / len);
        Some(Self {
            normal,
            w: normal.dot(a),
        })
    }

    fn flip(&mut self) {
        self.normal = self.normal.scale(-1.0);
        self.w = -self.w;
    }

    fn classify_polygon(&self, poly: &Polygon) -> u8 {
        counters::bump(|c| c.plane_tests += 1);
        const FRONT: u8 = 1;
        const BACK: u8 = 2;
        let mut mask = 0u8;
        for &v in &poly.verts {
            let t = self.normal.dot(v) - self.w;
            if t < -EPS {
                mask |= BACK;
            } else if t > EPS {
                mask |= FRONT;
            }
            if mask == (FRONT | BACK) {
                return mask;
            }
        }
        mask
    }

    fn split_polygon(
        &self,
        poly: &Polygon,
        coplanar_front: &mut Vec<Polygon>,
        coplanar_back: &mut Vec<Polygon>,
        front: &mut Vec<Polygon>,
        back: &mut Vec<Polygon>,
    ) {
        counters::bump(|c| c.plane_tests += 1);
        const COPLANAR: u8 = 0;
        const FRONT: u8 = 1;
        const BACK: u8 = 2;
        const SPANNING: u8 = 3;

        let mut poly_type = 0u8;
        let mut types = Vec::with_capacity(poly.verts.len());
        for &v in &poly.verts {
            let t = self.normal.dot(v) - self.w;
            let kind = if t < -EPS {
                BACK
            } else if t > EPS {
                FRONT
            } else {
                COPLANAR
            };
            poly_type |= kind;
            types.push(kind);
        }

        match poly_type {
            COPLANAR => {
                counters::bump(|c| c.coplanar_hits += 1);
                if self.normal.dot(poly.plane.normal) > 0.0 {
                    coplanar_front.push(poly.clone());
                } else {
                    coplanar_back.push(poly.clone());
                }
            }
            FRONT => front.push(poly.clone()),
            BACK => back.push(poly.clone()),
            SPANNING => {
                let mut f = Vec::with_capacity(poly.verts.len() + 1);
                let mut b = Vec::with_capacity(poly.verts.len() + 1);
                let n = poly.verts.len();
                for i in 0..n {
                    let j = (i + 1) % n;
                    let ti = types[i];
                    let tj = types[j];
                    let vi = poly.verts[i];
                    let vj = poly.verts[j];
                    if ti != BACK {
                        f.push(vi);
                    }
                    if ti != FRONT {
                        b.push(vi);
                    }
                    if (ti | tj) == SPANNING {
                        let denom = self.normal.dot(vj.sub(vi));
                        let t = if denom.abs() > 1e-12 {
                            (self.w - self.normal.dot(vi)) / denom
                        } else {
                            0.5
                        };
                        let mid = vi.add(vj.sub(vi).scale(t.clamp(0.0, 1.0)));
                        f.push(mid);
                        b.push(mid);
                    }
                }
                if f.len() >= 3 {
                    front.push(Polygon {
                        verts: f,
                        plane: poly.plane.clone(),
                        region: poly.region,
                    });
                }
                if b.len() >= 3 {
                    back.push(Polygon {
                        verts: b,
                        plane: poly.plane.clone(),
                        region: poly.region,
                    });
                }
            }
            _ => unreachable!(),
        }
    }
}

#[derive(Debug, Clone)]
struct Polygon {
    verts: Vec<Vec3>,
    plane: Plane,
    /// Regione (colore/materiale) del triangolo di origine; ereditata dagli split.
    region: u32,
}

impl Polygon {
    fn flip(&mut self) {
        self.verts.reverse();
        self.plane.flip();
    }

    fn aabb(&self) -> Aabb {
        let mut min = self.verts[0];
        let mut max = self.verts[0];
        for &v in &self.verts[1..] {
            min.x = min.x.min(v.x);
            min.y = min.y.min(v.y);
            min.z = min.z.min(v.z);
            max.x = max.x.max(v.x);
            max.y = max.y.max(v.y);
            max.z = max.z.max(v.z);
        }
        Aabb { min, max }
    }
}

/// Seleziona il piano di split più bilanciato campionando fino a 12 candidati.
fn pick_best_plane(polygons: &[Polygon]) -> Plane {
    let n = polygons.len();
    if n <= 4 {
        return polygons[0].plane.clone();
    }
    let samples = n.min(12);
    let step = (n / samples).max(1);
    let mut best_idx = 0usize;
    let mut best_score = usize::MAX;

    for s in 0..samples {
        let idx = (s * step) % n;
        let candidate = &polygons[idx].plane;
        let mut front = 0usize;
        let mut back = 0usize;
        let mut splits = 0usize;
        for p in polygons {
            match candidate.classify_polygon(p) {
                1 => front += 1,
                2 => back += 1,
                3 => splits += 1,
                _ => {}
            }
        }
        let score = front.abs_diff(back) + splits * 4;
        if score < best_score {
            best_score = score;
            best_idx = idx;
            if score == 0 {
                break;
            }
        }
    }
    polygons[best_idx].plane.clone()
}

#[derive(Debug, Clone)]
struct BspNode {
    plane: Option<Plane>,
    front: Option<Box<BspNode>>,
    back: Option<Box<BspNode>>,
    polygons: Vec<Polygon>,
}

impl BspNode {
    fn new(polygons: Vec<Polygon>) -> Self {
        let mut node = Self {
            plane: None,
            front: None,
            back: None,
            polygons: Vec::new(),
        };
        node.build(polygons);
        node
    }

    fn build(&mut self, polygons: Vec<Polygon>) {
        if polygons.is_empty() {
            return;
        }
        if self.plane.is_none() {
            self.plane = Some(pick_best_plane(&polygons));
        }
        let plane = self.plane.as_ref().unwrap().clone();
        let mut coplanar_front = Vec::new();
        let mut coplanar_back = Vec::new();
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polygons {
            plane.split_polygon(
                &p,
                &mut coplanar_front,
                &mut coplanar_back,
                &mut front,
                &mut back,
            );
        }
        self.polygons.extend(coplanar_front);
        self.polygons.extend(coplanar_back);
        if !front.is_empty() {
            if let Some(ref mut f) = self.front {
                f.build(front);
            } else {
                self.front = Some(Box::new(BspNode::new(front)));
            }
        }
        if !back.is_empty() {
            if let Some(ref mut b) = self.back {
                b.build(back);
            } else {
                self.back = Some(Box::new(BspNode::new(back)));
            }
        }
    }

    fn invert(&mut self) {
        for p in &mut self.polygons {
            p.flip();
        }
        if let Some(ref mut pl) = self.plane {
            pl.flip();
        }
        if let Some(ref mut f) = self.front {
            f.invert();
        }
        if let Some(ref mut b) = self.back {
            b.invert();
        }
        std::mem::swap(&mut self.front, &mut self.back);
    }

    fn clip_polygons(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        let Some(ref plane) = self.plane else {
            return polygons;
        };
        let mut coplanar_front = Vec::new();
        let mut coplanar_back = Vec::new();
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polygons {
            plane.split_polygon(
                &p,
                &mut coplanar_front,
                &mut coplanar_back,
                &mut front,
                &mut back,
            );
        }
        front.extend(coplanar_front);
        back.extend(coplanar_back);
        if let Some(ref f) = self.front {
            front = f.clip_polygons(front);
        }
        if let Some(ref b) = self.back {
            back = b.clip_polygons(back);
        } else {
            back.clear();
        }
        front.extend(back);
        front
    }

    fn clip_to(&mut self, bsp: &BspNode) {
        self.polygons = bsp.clip_polygons(std::mem::take(&mut self.polygons));
        if let Some(ref mut f) = self.front {
            f.clip_to(bsp);
        }
        if let Some(ref mut b) = self.back {
            b.clip_to(bsp);
        }
    }

    fn all_polygons(&self, out: &mut Vec<Polygon>) {
        out.extend(self.polygons.iter().cloned());
        if let Some(ref f) = self.front {
            f.all_polygons(out);
        }
        if let Some(ref b) = self.back {
            b.all_polygons(out);
        }
    }
}

fn overlap_aabb(a: &Aabb, b: &Aabb, pad: f64) -> Option<Aabb> {
    let min = Vec3::new(
        a.min.x.max(b.min.x) - pad,
        a.min.y.max(b.min.y) - pad,
        a.min.z.max(b.min.z) - pad,
    );
    let max = Vec3::new(
        a.max.x.min(b.max.x) + pad,
        a.max.y.min(b.max.y) + pad,
        a.max.z.min(b.max.z) + pad,
    );
    if min.x <= max.x && min.y <= max.y && min.z <= max.z {
        Some(Aabb { min, max })
    } else {
        None
    }
}

fn expand_aabb(b: &Aabb, pad: f64) -> Aabb {
    Aabb {
        min: Vec3::new(b.min.x - pad, b.min.y - pad, b.min.z - pad),
        max: Vec3::new(b.max.x + pad, b.max.y + pad, b.max.z + pad),
    }
}

fn mesh_to_polygons(mesh: &Mesh) -> Vec<Polygon> {
    let mut polys = Vec::with_capacity(mesh.triangles.len());
    for (ti, &[i0, i1, i2]) in mesh.triangles.iter().enumerate() {
        let a = mesh.vertices[i0 as usize];
        let b = mesh.vertices[i1 as usize];
        let c = mesh.vertices[i2 as usize];
        if let Some(plane) = Plane::from_points(a, b, c) {
            polys.push(Polygon {
                verts: vec![a, b, c],
                plane,
                region: mesh.region_of(ti),
            });
        }
    }
    polys
}
fn partition_by_regions(polys: Vec<Polygon>, regions: &[Aabb]) -> (Vec<Polygon>, Vec<Polygon>) {
    let index = RegionIndex::new(regions);
    let mut active = Vec::with_capacity(polys.len());
    let mut untouched = Vec::new();
    for p in polys {
        let pb = p.aabb();
        if index.any_intersects(&pb) {
            active.push(p);
        } else {
            untouched.push(p);
        }
    }
    (active, untouched)
}

fn polygons_to_mesh(polys: Vec<Polygon>) -> Mesh {
    let colored = polys.iter().any(|p| p.region != 0);
    let mut vertices = Vec::with_capacity(polys.len() * 3);
    let mut triangles = Vec::with_capacity(polys.len());
    let mut regions = Vec::new();
    for p in polys {
        if p.verts.len() < 3 {
            continue;
        }
        let base = vertices.len() as u32;
        vertices.extend(p.verts.iter().copied());
        for i in 1..(p.verts.len() as u32 - 1) {
            triangles.push([base, base + i, base + i + 1]);
            if colored {
                regions.push(p.region);
            }
        }
    }
    let mut mesh = Mesh::new(vertices, triangles);
    mesh.regions = regions;
    mesh.weld_vertices(1e-5);
    mesh
}
pub fn csg_union(a_mesh: &Mesh, b_mesh: &Mesh) -> Mesh {
    if a_mesh.is_empty() {
        counters::bump(|c| c.boolean_noops += 1);
        return b_mesh.clone();
    }
    if b_mesh.is_empty() {
        counters::bump(|c| c.boolean_noops += 1);
        return a_mesh.clone();
    }
    let Some(region) = overlap_aabb(&a_mesh.aabb(), &b_mesh.aabb(), 1e-3) else {
        counters::bump(|c| c.boolean_noops += 1);
        let mut out = a_mesh.clone();
        out.append(b_mesh);
        return out;
    };

    let (active_a, mut untouched) = partition_by_regions(mesh_to_polygons(a_mesh), &[region]);
    let (active_b, untouched_b) = partition_by_regions(mesh_to_polygons(b_mesh), &[region]);
    untouched.extend(untouched_b);
    counters::bump(|c| {
        c.booleans += 1;
        c.bsp_polygons += (active_a.len() + active_b.len()) as u64;
    });

    let mut a = BspNode::new(active_a);
    let mut b = BspNode::new(active_b);
    a.clip_to(&b);
    b.clip_to(&a);
    b.invert();
    b.clip_to(&a);
    b.invert();
    let mut polys = Vec::new();
    b.all_polygons(&mut polys);
    a.build(polys);
    a.all_polygons(&mut untouched);
    polygons_to_mesh(untouched)
}

pub fn csg_difference(a_mesh: &Mesh, b_mesh: &Mesh) -> Mesh {
    if a_mesh.is_empty() || b_mesh.is_empty() {
        counters::bump(|c| c.boolean_noops += 1);
        return a_mesh.clone();
    }
    let Some(region) = overlap_aabb(&a_mesh.aabb(), &b_mesh.aabb(), 1e-3) else {
        counters::bump(|c| c.boolean_noops += 1);
        return a_mesh.clone();
    };
    csg_difference_with_regions(a_mesh.clone(), b_mesh, &[region])
}

/// Prende `a_mesh` per valore: nel caso no-op lo restituisce senza copiarlo.
fn csg_difference_with_regions(a_mesh: Mesh, b_mesh: &Mesh, regions: &[Aabb]) -> Mesh {
    // Broadphase: se nessuna regione tocca il bbox di A, nessun poligono di A è attivo.
    let a_box = a_mesh.aabb();
    if a_mesh.is_empty() || !regions.iter().any(|r| r.intersects(&a_box)) {
        counters::bump(|c| c.boolean_noops += 1);
        return a_mesh;
    }
    let (active_a, mut untouched_a) = partition_by_regions(mesh_to_polygons(&a_mesh), regions);
    let (active_b, _) = partition_by_regions(mesh_to_polygons(b_mesh), regions);
    if active_a.is_empty() || active_b.is_empty() {
        counters::bump(|c| c.boolean_noops += 1);
        return a_mesh;
    }
    counters::bump(|c| {
        c.booleans += 1;
        c.bsp_polygons += (active_a.len() + active_b.len()) as u64;
    });

    let mut a = BspNode::new(active_a);
    let mut b = BspNode::new(active_b);
    a.invert();
    a.clip_to(&b);
    b.clip_to(&a);
    b.invert();
    b.clip_to(&a);
    b.invert();
    let mut polys = Vec::new();
    b.all_polygons(&mut polys);
    a.build(polys);
    a.invert();
    a.all_polygons(&mut untouched_a);
    polygons_to_mesh(untouched_a)
}

pub fn csg_intersection(a_mesh: &Mesh, b_mesh: &Mesh) -> Mesh {
    if a_mesh.is_empty() || b_mesh.is_empty() {
        counters::bump(|c| c.boolean_noops += 1);
        return Mesh::default();
    }
    let Some(region) = overlap_aabb(&a_mesh.aabb(), &b_mesh.aabb(), 1e-3) else {
        counters::bump(|c| c.boolean_noops += 1);
        return Mesh::default();
    };

    let (active_a, _) = partition_by_regions(mesh_to_polygons(a_mesh), &[region]);
    let (active_b, _) = partition_by_regions(mesh_to_polygons(b_mesh), &[region]);
    if active_a.is_empty() || active_b.is_empty() {
        counters::bump(|c| c.boolean_noops += 1);
        return Mesh::default();
    }
    counters::bump(|c| {
        c.booleans += 1;
        c.bsp_polygons += (active_a.len() + active_b.len()) as u64;
    });

    let mut a = BspNode::new(active_a);
    let mut b = BspNode::new(active_b);
    a.invert();
    b.clip_to(&a);
    b.invert();
    a.clip_to(&b);
    b.clip_to(&a);
    let mut polys = Vec::new();
    b.all_polygons(&mut polys);
    a.build(polys);
    a.invert();
    let mut out = Vec::new();
    a.all_polygons(&mut out);
    polygons_to_mesh(out)
}

/// Griglia uniforme incrementale per un batch di AABB: risponde "questo box tocca uno di quelli
/// già nel batch?" in ~O(1) invece di scandirli tutti. Stesso risultato di una scansione lineare
/// (due box che si intersecano condividono sempre almeno una cella).
struct BatchGrid {
    inv_cell: f64,
    cells: HashMap<(i64, i64, i64), Vec<u32>>,
    /// Box che coprirebbero troppe celle: controllati linearmente.
    big: Vec<u32>,
    boxes: Vec<Aabb>,
}

impl BatchGrid {
    const MAX_CELLS: i64 = 512;

    fn new(cell: f64) -> Self {
        Self {
            inv_cell: 1.0 / cell,
            cells: HashMap::new(),
            big: Vec::new(),
            boxes: Vec::new(),
        }
    }

    fn range(&self, b: &Aabb) -> [(i64, i64); 3] {
        let f = |lo: f64, hi: f64| {
            (
                (lo * self.inv_cell).floor() as i64,
                (hi * self.inv_cell).floor() as i64,
            )
        };
        [
            f(b.min.x, b.max.x),
            f(b.min.y, b.max.y),
            f(b.min.z, b.max.z),
        ]
    }

    fn span(r: &[(i64, i64); 3]) -> i64 {
        r.iter()
            .map(|(lo, hi)| (hi - lo + 1).max(1))
            .fold(1i64, |a, n| a.saturating_mul(n))
    }

    fn intersects_any(&self, q: &Aabb) -> bool {
        if self
            .big
            .iter()
            .any(|&i| self.boxes[i as usize].intersects(q))
        {
            return true;
        }
        let r = self.range(q);
        if Self::span(&r) > Self::MAX_CELLS {
            return self.boxes.iter().any(|b| b.intersects(q));
        }
        for x in r[0].0..=r[0].1 {
            for y in r[1].0..=r[1].1 {
                for z in r[2].0..=r[2].1 {
                    if let Some(list) = self.cells.get(&(x, y, z)) {
                        if list.iter().any(|&i| self.boxes[i as usize].intersects(q)) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn insert(&mut self, b: Aabb) {
        let id = self.boxes.len() as u32;
        let r = self.range(&b);
        self.boxes.push(b);
        if Self::span(&r) > Self::MAX_CELLS {
            self.big.push(id);
            return;
        }
        for x in r[0].0..=r[0].1 {
            for y in r[1].0..=r[1].1 {
                for z in r[2].0..=r[2].1 {
                    self.cells.entry((x, y, z)).or_default().push(id);
                }
            }
        }
    }
}

/// Raggruppa solidi mutuamente disgiunti mantenendo la lista delle AABB individuali.
/// Semantica "first-fit" nell'ordine di ingresso (invariata): il risultato è identico alla
/// scansione lineare originale, ma ogni inserimento costa ~O(1) grazie a [`BatchGrid`].
fn merge_disjoint_batches<M: AsRef<Mesh>>(meshes: &[M]) -> Vec<(Vec<Aabb>, Mesh)> {
    let boxes: Vec<Option<Aabb>> = meshes
        .iter()
        .map(|m| {
            let m = m.as_ref();
            (!m.is_empty()).then(|| expand_aabb(&m.aabb(), 1e-3))
        })
        .collect();
    // Dimensione cella = estensione massima media (deterministica, dipende solo dall'input).
    let (sum, n) = boxes.iter().flatten().fold((0.0f64, 0usize), |(s, n), b| {
        let e = b.size();
        (s + e.x.max(e.y).max(e.z), n + 1)
    });
    let cell = if n > 0 {
        (sum / n as f64).max(1e-2)
    } else {
        1.0
    };

    let mut grids: Vec<BatchGrid> = Vec::new();
    let mut batches: Vec<(Vec<Aabb>, Mesh)> = Vec::new();
    for (m, mb) in meshes.iter().zip(&boxes) {
        let Some(m_box) = *mb else { continue };
        if let Some(pos) = grids.iter().position(|g| !g.intersects_any(&m_box)) {
            grids[pos].insert(m_box);
            let (boxes, b_mesh) = &mut batches[pos];
            b_mesh.append(m.as_ref());
            boxes.push(m_box);
        } else {
            let mut g = BatchGrid::new(cell);
            g.insert(m_box);
            grids.push(g);
            batches.push((vec![m_box], m.as_ref().clone()));
        }
    }
    batches
}

/// Unione booleana multipla: batching degli operandi disgiunti (una sola passata) e poi
/// riduzione ad albero bilanciato con ordine fisso (coppie adiacenti, l'ultimo dispari passa
/// al livello successivo): O(n log k) invece della catena sinistra O(n·k).
pub fn csg_union_many<M: AsRef<Mesh>>(meshes: &[M]) -> Mesh {
    let mut level: Vec<Mesh> = merge_disjoint_batches(meshes)
        .into_iter()
        .map(|(_, m)| m)
        .collect();
    if level.is_empty() {
        return Mesh::default();
    }
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        let mut it = level.into_iter();
        while let Some(a) = it.next() {
            match it.next() {
                Some(b) => next.push(csg_union(&a, &b)),
                None => next.push(a),
            }
        }
        level = next;
    }
    let mut acc = level.pop().expect("non-empty");
    acc.stitch_t_junctions(1e-4);
    acc
}

/// Differenza booleana multipla: scarta subito i cutter il cui AABB non tocca la base
/// (la differenza sarebbe un no-op), poi sottrae per batch di cutter disgiunti.
pub fn csg_difference_many<M: AsRef<Mesh>>(base: Mesh, subtractors: &[M]) -> Mesh {
    if base.is_empty() || subtractors.is_empty() {
        return base;
    }
    let base_box = expand_aabb(&base.aabb(), 1e-3);
    let relevant: Vec<&Mesh> = subtractors
        .iter()
        .map(AsRef::as_ref)
        .filter(|m| {
            let keep = !m.is_empty() && base_box.intersects(&m.aabb());
            if !keep {
                counters::bump(|c| c.cutters_skipped += 1);
            }
            keep
        })
        .collect();
    if relevant.is_empty() {
        return base;
    }
    let batches = merge_disjoint_batches(&relevant);
    let mut acc = base;
    for (sub_boxes, sub) in batches {
        acc = csg_difference_with_regions(acc, &sub, &sub_boxes);
    }
    acc.stitch_t_junctions(1e-4);
    acc
}

#[inline]
fn get_or_insert_v(
    old_idx: u32,
    pts: &[Vec3],
    out_verts: &mut Vec<Vec3>,
    vert_map: &mut HashMap<u32, u32>,
) -> u32 {
    if let Some(&ni) = vert_map.get(&old_idx) {
        ni
    } else {
        let ni = out_verts.len() as u32;
        out_verts.push(pts[old_idx as usize]);
        vert_map.insert(old_idx, ni);
        ni
    }
}

/// Calcola il guscio convesso 3D (Convex Hull) unendo le facce coplanari in poligoni convessi puliti.
pub fn csg_hull<M: AsRef<Mesh>>(meshes: &[M]) -> Mesh {
    let mut cloud = Mesh::default();
    for m in meshes {
        cloud.append(m.as_ref());
    }
    cloud.weld_vertices(1e-5);
    let pts = &cloud.vertices;
    if pts.len() < 4 {
        return Mesh::default();
    }

    let (mut min_i, mut max_i) = (0usize, 0usize);
    for (i, &p) in pts.iter().enumerate() {
        if p.x < pts[min_i].x
            || (p.x == pts[min_i].x
                && (p.y < pts[min_i].y || (p.y == pts[min_i].y && p.z < pts[min_i].z)))
        {
            min_i = i;
        }
        if p.x > pts[max_i].x
            || (p.x == pts[max_i].x
                && (p.y > pts[max_i].y || (p.y == pts[max_i].y && p.z > pts[max_i].z)))
        {
            max_i = i;
        }
    }
    if min_i == max_i {
        return Mesh::default();
    }

    let ab = pts[max_i].sub(pts[min_i]);
    let ab_len_sq = ab.dot(ab);
    if ab_len_sq < 1e-18 {
        return Mesh::default();
    }
    let mut third_i = None;
    let mut best_line_d2 = 1e-12;
    for (i, &p) in pts.iter().enumerate() {
        if i == min_i || i == max_i {
            continue;
        }
        let cross = ab.cross(p.sub(pts[min_i]));
        let d2 = cross.dot(cross) / ab_len_sq;
        if d2 > best_line_d2 {
            best_line_d2 = d2;
            third_i = Some(i);
        }
    }
    let Some(i2) = third_i else {
        return Mesh::default();
    };

    let base_n = pts[max_i]
        .sub(pts[min_i])
        .cross(pts[i2].sub(pts[min_i]))
        .normalize();
    let base_w = base_n.dot(pts[min_i]);
    let mut fourth_i = None;
    let mut best_plane_d = 1e-6;
    for (i, &p) in pts.iter().enumerate() {
        if i == min_i || i == max_i || i == i2 {
            continue;
        }
        let d = (base_n.dot(p) - base_w).abs();
        if d > best_plane_d {
            best_plane_d = d;
            fourth_i = Some(i);
        }
    }
    let Some(i3) = fourth_i else {
        return Mesh::default();
    };

    let (a, b, c, d) = (min_i as u32, max_i as u32, i2 as u32, i3 as u32);
    let mut faces: Vec<[u32; 3]> = if base_n.dot(pts[i3]) - base_w > 0.0 {
        vec![[a, c, b], [a, b, d], [b, c, d], [c, a, d]]
    } else {
        vec![[a, b, c], [a, d, b], [b, d, c], [c, d, a]]
    };

    let face_signed_dist = |f: [u32; 3], p: Vec3| -> f64 {
        let va = pts[f[0] as usize];
        let vb = pts[f[1] as usize];
        let vc = pts[f[2] as usize];
        let n = vb.sub(va).cross(vc.sub(va)).normalize();
        n.dot(p.sub(va))
    };

    for (idx, &p) in pts.iter().enumerate() {
        let p_u32 = idx as u32;
        if p_u32 == a || p_u32 == b || p_u32 == c || p_u32 == d {
            continue;
        }
        let mut visible = vec![false; faces.len()];
        let mut any_visible = false;
        for (fi, &f) in faces.iter().enumerate() {
            if face_signed_dist(f, p) > 1e-6 {
                visible[fi] = true;
                any_visible = true;
            }
        }
        if !any_visible {
            continue;
        }

        let mut edge_counts: HashMap<(u32, u32), usize> = HashMap::new();
        for (fi, &f) in faces.iter().enumerate() {
            if visible[fi] {
                for (u, v) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                    *edge_counts.entry((u, v)).or_insert(0) += 1;
                }
            }
        }

        let mut horizon = Vec::new();
        for &(u, v) in edge_counts.keys() {
            if !edge_counts.contains_key(&(v, u)) {
                horizon.push((u, v));
            }
        }
        // HashMap ha ordine di iterazione casuale: ordina per avere facce in ordine fisso.
        horizon.sort_unstable();

        let mut next_faces = Vec::with_capacity(faces.len() + horizon.len());
        for (fi, f) in faces.into_iter().enumerate() {
            if !visible[fi] {
                next_faces.push(f);
            }
        }
        for (u, v) in horizon {
            next_faces.push([u, v, p_u32]);
        }
        faces = next_faces;
    }

    // Raggruppa le facce coplanari in poligoni convessi per evitare triangoli sliver
    let mut plane_groups: Vec<(Plane, Vec<[u32; 3]>)> = Vec::new();
    for f in faces {
        let va = pts[f[0] as usize];
        let vb = pts[f[1] as usize];
        let vc = pts[f[2] as usize];
        let Some(pl) = Plane::from_points(va, vb, vc) else {
            continue;
        };
        if let Some((_, group)) = plane_groups
            .iter_mut()
            .find(|(gpl, _)| gpl.normal.dot(pl.normal) > 0.99999 && (gpl.w - pl.w).abs() < 1e-4)
        {
            group.push(f);
        } else {
            plane_groups.push((pl, vec![f]));
        }
    }

    let mut out_verts: Vec<Vec3> = Vec::new();
    let mut out_tris: Vec<[u32; 3]> = Vec::new();
    let mut vert_map: HashMap<u32, u32> = HashMap::new();

    for (pl, group) in plane_groups {
        if group.len() == 1 {
            let f = group[0];
            let t0 = get_or_insert_v(f[0], pts, &mut out_verts, &mut vert_map);
            let t1 = get_or_insert_v(f[1], pts, &mut out_verts, &mut vert_map);
            let t2 = get_or_insert_v(f[2], pts, &mut out_verts, &mut vert_map);
            out_tris.push([t0, t1, t2]);
            continue;
        }

        // Estrai gli spigoli esterni del gruppo coplanare
        let mut edge_cnt: HashMap<(u32, u32), usize> = HashMap::new();
        for &[f0, f1, f2] in &group {
            for (u, v) in [(f0, f1), (f1, f2), (f2, f0)] {
                *edge_cnt.entry((u, v)).or_insert(0) += 1;
            }
        }
        let mut next_edge: HashMap<u32, u32> = HashMap::new();
        for &(u, v) in edge_cnt.keys() {
            if !edge_cnt.contains_key(&(v, u)) {
                next_edge.insert(u, v);
            }
        }
        let Some(&start) = next_edge.keys().min() else {
            continue;
        };
        let mut loop_verts = Vec::with_capacity(next_edge.len());
        let mut cur = start;
        for _ in 0..=next_edge.len() {
            loop_verts.push(cur);
            let Some(&nxt) = next_edge.get(&cur) else {
                break;
            };
            cur = nxt;
            if cur == start {
                break;
            }
        }
        if loop_verts.len() < 3 {
            continue;
        }

        // Triangola dal baricentro del poligono convesso (evita ventagli con angoli acuti)
        let mut center = Vec3::ZERO;
        for &vid in &loop_verts {
            center = center.add(pts[vid as usize]);
        }
        center = center.scale(1.0 / (loop_verts.len() as f64));
        let center_idx = out_verts.len() as u32;
        out_verts.push(center);

        for i in 0..loop_verts.len() {
            let u = get_or_insert_v(loop_verts[i], pts, &mut out_verts, &mut vert_map);
            let v = get_or_insert_v(
                loop_verts[(i + 1) % loop_verts.len()],
                pts,
                &mut out_verts,
                &mut vert_map,
            );
            if u != v {
                let n_chk = out_verts[u as usize]
                    .sub(center)
                    .cross(out_verts[v as usize].sub(center));
                if n_chk.dot(pl.normal) >= 0.0 {
                    out_tris.push([center_idx, u, v]);
                } else {
                    out_tris.push([center_idx, v, u]);
                }
            }
        }
    }

    Mesh::new(out_verts, out_tris)
}
