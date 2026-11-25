//! Operazioni booleane CSG 3D (BSP bilanciato + filtro AABB per-componente) e Convex Hull 3D (M-07).

use crate::mesh::{Aabb, Mesh, Vec3};
use std::collections::HashMap;

const EPS: f64 = 1e-5;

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
                    });
                }
                if b.len() >= 3 {
                    back.push(Polygon {
                        verts: b,
                        plane: poly.plane.clone(),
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
    for &[i0, i1, i2] in &mesh.triangles {
        let a = mesh.vertices[i0 as usize];
        let b = mesh.vertices[i1 as usize];
        let c = mesh.vertices[i2 as usize];
        if let Some(plane) = Plane::from_points(a, b, c) {
            polys.push(Polygon {
                verts: vec![a, b, c],
                plane,
            });
        }
    }
    polys
}

fn partition_by_regions(polys: Vec<Polygon>, regions: &[Aabb]) -> (Vec<Polygon>, Vec<Polygon>) {
    let mut active = Vec::with_capacity(polys.len());
    let mut untouched = Vec::new();
    for p in polys {
        let pb = p.aabb();
        if regions.iter().any(|r| pb.intersects(r)) {
            active.push(p);
        } else {
            untouched.push(p);
        }
    }
    (active, untouched)
}

fn polygons_to_mesh(polys: Vec<Polygon>) -> Mesh {
    let mut vertices = Vec::with_capacity(polys.len() * 3);
    let mut triangles = Vec::with_capacity(polys.len());
    for p in polys {
        if p.verts.len() < 3 {
            continue;
        }
        let base = vertices.len() as u32;
        vertices.extend(p.verts.iter().copied());
        for i in 1..(p.verts.len() as u32 - 1) {
            triangles.push([base, base + i, base + i + 1]);
        }
    }
    let mut mesh = Mesh::new(vertices, triangles);
    mesh.weld_vertices(1e-5);
    mesh
}

pub fn csg_union(a_mesh: &Mesh, b_mesh: &Mesh) -> Mesh {
    if a_mesh.is_empty() {
        return b_mesh.clone();
    }
    if b_mesh.is_empty() {
        return a_mesh.clone();
    }
    let Some(region) = overlap_aabb(&a_mesh.aabb(), &b_mesh.aabb(), 1e-3) else {
        let mut out = a_mesh.clone();
        out.append(b_mesh);
        return out;
    };

    let (active_a, mut untouched) = partition_by_regions(mesh_to_polygons(a_mesh), &[region]);
    let (active_b, untouched_b) = partition_by_regions(mesh_to_polygons(b_mesh), &[region]);
    untouched.extend(untouched_b);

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
        return a_mesh.clone();
    }
    let Some(region) = overlap_aabb(&a_mesh.aabb(), &b_mesh.aabb(), 1e-3) else {
        return a_mesh.clone();
    };
    csg_difference_with_regions(a_mesh, b_mesh, &[region])
}

fn csg_difference_with_regions(a_mesh: &Mesh, b_mesh: &Mesh, regions: &[Aabb]) -> Mesh {
    let (active_a, mut untouched_a) = partition_by_regions(mesh_to_polygons(a_mesh), regions);
    let (active_b, _) = partition_by_regions(mesh_to_polygons(b_mesh), regions);
    if active_a.is_empty() || active_b.is_empty() {
        return a_mesh.clone();
    }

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
        return Mesh::default();
    }
    let Some(region) = overlap_aabb(&a_mesh.aabb(), &b_mesh.aabb(), 1e-3) else {
        return Mesh::default();
    };

    let (active_a, _) = partition_by_regions(mesh_to_polygons(a_mesh), &[region]);
    let (active_b, _) = partition_by_regions(mesh_to_polygons(b_mesh), &[region]);
    if active_a.is_empty() || active_b.is_empty() {
        return Mesh::default();
    }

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

/// Raggruppa solidi mutuamente disgiunti mantenendo la lista delle AABB individuali.
fn merge_disjoint_batches(meshes: Vec<Mesh>) -> Vec<(Vec<Aabb>, Mesh)> {
    let mut batches: Vec<(Vec<Aabb>, Mesh)> = Vec::new();
    for m in meshes {
        if m.is_empty() {
            continue;
        }
        let m_box = expand_aabb(&m.aabb(), 1e-3);
        if let Some((boxes, b_mesh)) = batches
            .iter_mut()
            .find(|(existing_boxes, _)| existing_boxes.iter().all(|eb| !eb.intersects(&m_box)))
        {
            b_mesh.append(&m);
            boxes.push(m_box);
        } else {
            batches.push((vec![m_box], m));
        }
    }
    batches
}

/// Unione booleana multipla con batching automatico degli operandi disgiunti.
pub fn csg_union_many(meshes: Vec<Mesh>) -> Mesh {
    let batches = merge_disjoint_batches(meshes);
    let mut iter = batches.into_iter();
    let Some((_, mut acc)) = iter.next() else {
        return Mesh::default();
    };
    for (_, next) in iter {
        acc = csg_union(&acc, &next);
    }
    acc.stitch_t_junctions(1e-4);
    acc
}

/// Differenza booleana multipla con filtro AABB per singolo cutter.
pub fn csg_difference_many(base: Mesh, subtractors: Vec<Mesh>) -> Mesh {
    if base.is_empty() || subtractors.is_empty() {
        return base;
    }
    let batches = merge_disjoint_batches(subtractors);
    let mut acc = base;
    for (sub_boxes, sub) in batches {
        acc = csg_difference_with_regions(&acc, &sub, &sub_boxes);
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
pub fn csg_hull(meshes: &[Mesh]) -> Mesh {
    let mut cloud = Mesh::default();
    for m in meshes {
        cloud.append(m);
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
        let Some(&start) = next_edge.keys().next() else {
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
