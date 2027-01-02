// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Kernel geometrico e tassellazione per Sloth (M-07, §20 fallback nativo).

pub mod adaptive_mesher;
pub mod along;
pub mod body_sil;
pub mod bounds;
pub mod brushes;
pub mod csg;
pub mod field;
pub mod generators;
pub mod loft;
pub mod measure;
pub mod mesh;
pub mod paint;
pub mod patch;
pub mod primitives;
pub mod region;
pub mod surface_coords;
pub mod sweep;
pub mod thread;
pub mod topo;
pub use sloth_geom2 as shape2;
pub mod trace;
pub use bounds::{BoundsMemo, analytic_bounds};
pub use csg::counters::CsgCounters;
pub use mesh::{Aabb, ManifoldCheck, Mesh, MeshStats, Vec3};

use bounds::{expand, intersect_aabb, unsupported_error, validate_primitive};
use csg::{csg_difference_many, csg_hull, csg_intersection, csg_union_many};
use primitives::{tessellate_box, tessellate_cylinder, tessellate_sphere, tessellate_torus};
use sloth_ir::{IrArena, IrHash, IrOp, NodeId};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub enum KernelError {
    InvalidDimensions(&'static str),
    UnsupportedOp(&'static str),
    /// Nodo 2D (regione) usato dove serve un solido.
    NotSolid(&'static str),
    NonManifoldResult(ManifoldCheck),
    /// Errore del backend geometrico (es. Manifold), non dovuto a input invalido.
    Backend(String),
}

impl std::fmt::Display for KernelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KernelError::InvalidDimensions(msg) => write!(f, "invalid primitive dimensions: {msg}"),
            KernelError::UnsupportedOp(op) => {
                write!(
                    f,
                    "operation `{op}` requires the full Manifold WASM backend (M-00)"
                )
            }
            KernelError::NotSolid(op) => {
                write!(
                    f,
                    "node `{op}` is a 2D region, not a solid (use extrude/revolve)"
                )
            }
            KernelError::Backend(msg) => write!(f, "geometry backend error: {msg}"),
            KernelError::NonManifoldResult(chk) => write!(
                f,
                "resulting mesh is not a closed 2-manifold (boundary_edges={}, non_manifold_edges={})",
                chk.boundary_edges, chk.non_manifold_edges
            ),
        }
    }
}

impl std::error::Error for KernelError {}

/// Astrazione del kernel geometrico (supporta sia backend nativo §20 sia Manifold WASM M-00).
pub trait GeometryKernel {
    fn backend_name(&self) -> &'static str;

    /// Contatori deterministici (default: tutti a zero).
    fn stats(&self) -> KernelStats {
        KernelStats::default()
    }

    /// Assegna una regione (colore/materiale) a tutti i triangoli del risultato del nodo con
    /// questo hash; `0` la rimuove. Va chiamato prima di valutare il nodo. Default: ignorato (M-39).
    fn set_region(&mut self, _hash: IrHash, _region: u32) {}

    /// Restituisce la mesh condivisa: nessuna copia se il nodo è in cache.
    fn evaluate(&mut self, arena: &IrArena, root: NodeId) -> Result<Arc<Mesh>, KernelError>;

    /// Comodità per chi deve mutare la mesh (`place_on_bed_centered`, `canonicalize`, ...):
    /// copia solo se la mesh è ancora condivisa con la cache.
    fn evaluate_owned(&mut self, arena: &IrArena, root: NodeId) -> Result<Mesh, KernelError> {
        self.evaluate(arena, root)
            .map(|m| Arc::try_unwrap(m).unwrap_or_else(|shared| (*shared).clone()))
    }
}

/// Cache di sola lettura, condivisibile tra artefatti/thread (`Arc`): mappa `IrHash -> Arc<Mesh>`.
/// L'hash è stabile tra arene clonate, il `NodeId` no. Si legge soltanto (mai iterata per
/// produrre output), quindi non introduce non-determinismo e non richiede lock.
#[derive(Debug, Clone, Default)]
pub struct FrozenCache(Arc<HashMap<IrHash, Arc<Mesh>>>);

impl FrozenCache {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Contatori deterministici (non dipendono dal tempo) per i test di regressione.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KernelStats {
    pub cache_hits: u64,
    pub frozen_hits: u64,
    pub cache_misses: u64,
    /// Tagli o intersezioni risolti col bbox analitico senza tassellare né eseguire booleane.
    pub bounds_skips: u64,
    pub csg: CsgCounters,
    /// Operazioni eseguite da Manifold.
    pub manifold_ops: u64,
    /// Operazioni ricadute sul BSP.
    pub fallback_ops: u64,
    /// Importazioni di mesh in Manifold.
    pub conversions: u64,
    /// Componenti sotto `cell^3` scartate da `field_to_solid`.
    pub dropped_components: u64,
}

/// Costruisce e valida una mesh poliedrica chiusa 2-manifold con orientamento esterno positivo.
pub fn build_polyhedron_mesh(
    vertices: &[[f64; 3]],
    triangles: &[[u32; 3]],
) -> Result<Mesh, KernelError> {
    let verts = vertices
        .iter()
        .map(|v| Vec3::new(v[0], v[1], v[2]))
        .collect();
    let mut mesh = Mesh::new(verts, triangles.to_vec());
    if mesh.signed_volume_mm3() < 0.0 {
        for tri in &mut mesh.triangles {
            tri.swap(1, 2);
        }
    }
    let chk = mesh.check_manifold();
    if !chk.is_valid_solid() {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}

/// Kernel CSG puro Rust con caching automatico tramite `IrHash` BLAKE3.
///
/// Uso con artefatti: valuta i globali con un kernel, chiama [`freeze`](Self::freeze), poi crea
/// un kernel per artefatto con [`with_frozen`](Self::with_frozen): ognuno ha un overlay locale
/// privato sopra la base condivisa.
#[derive(Debug, Default)]
pub struct FallbackMeshKernel {
    base: FrozenCache,
    cache: HashMap<IrHash, Arc<Mesh>>,
    bounds: BoundsMemo,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub frozen_hits: u64,
    pub bounds_skips: u64,
    pub csg: CsgCounters,
    pub dropped_components: u64,
    /// Regione per nodo (hash), applicata al risultato del nodo (M-39).
    paint: HashMap<IrHash, u32>,
}

impl FallbackMeshKernel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Kernel con overlay vuoto sopra una cache congelata.
    pub fn with_frozen(base: FrozenCache) -> Self {
        Self {
            base,
            ..Self::default()
        }
    }

    /// Congela base + overlay in una struttura `Arc` di sola lettura.
    pub fn freeze(self) -> FrozenCache {
        if self.cache.is_empty() {
            return self.base;
        }
        let mut merged: HashMap<IrHash, Arc<Mesh>> =
            HashMap::with_capacity(self.base.0.len() + self.cache.len());
        merged.extend(self.base.0.iter().map(|(k, v)| (*k, Arc::clone(v))));
        merged.extend(self.cache);
        FrozenCache(Arc::new(merged))
    }

    pub fn stats(&self) -> KernelStats {
        KernelStats {
            cache_hits: self.cache_hits,
            frozen_hits: self.frozen_hits,
            cache_misses: self.cache_misses,
            bounds_skips: self.bounds_skips,
            csg: self.csg,
            dropped_components: self.dropped_components,
            ..KernelStats::default()
        }
    }

    /// Bbox analitico del nodo (O(nodi), nessuna mesh). Vedi [`bounds`] per la semantica.
    pub fn analytic_bounds(
        &mut self,
        arena: &IrArena,
        id: NodeId,
    ) -> Result<Option<Aabb>, KernelError> {
        self.bounds.bounds(arena, id)
    }

    fn eval_node(&mut self, arena: &IrArena, id: NodeId) -> Result<Arc<Mesh>, KernelError> {
        let node = arena.get(id);
        if let Some(cached) = self.cache.get(&node.hash) {
            self.cache_hits += 1;
            return Ok(Arc::clone(cached));
        }
        if let Some(cached) = self.base.0.get(&node.hash) {
            self.frozen_hits += 1;
            return Ok(Arc::clone(cached));
        }
        self.cache_misses += 1;

        let mut mesh = match &node.op {
            op @ (IrOp::Box { .. }
            | IrOp::Cylinder { .. }
            | IrOp::Sphere { .. }
            | IrOp::Torus { .. }
            | IrOp::Polyhedron { .. }) => {
                validate_primitive(op)?;
                match op {
                    IrOp::Box { x, y, z, center } => tessellate_box(*x, *y, *z, *center),
                    IrOp::Cylinder {
                        r_bottom,
                        r_top,
                        h,
                        segments,
                        center,
                    } => tessellate_cylinder(*r_bottom, *r_top, *h, *segments, *center),
                    IrOp::Sphere { r, segments } => tessellate_sphere(*r, *segments),
                    IrOp::Torus {
                        major_r,
                        minor_r,
                        major_segments,
                        minor_segments,
                    } => tessellate_torus(*major_r, *minor_r, *major_segments, *minor_segments),
                    IrOp::Polyhedron {
                        vertices,
                        triangles,
                    } => build_polyhedron_mesh(vertices, triangles)?,
                    _ => unreachable!(),
                }
            }
            IrOp::Extrude {
                profile,
                height,
                twist_rad,
                scale_top,
            } => {
                let region = region::realize_region(arena, *profile)?;
                sweep::extrude_region(&region, *height, *twist_rad, *scale_top)?
            }
            IrOp::Revolve {
                profile,
                angle_rad,
                segments,
            } => {
                let region = region::realize_region(arena, *profile)?;
                sweep::revolve_region(&region, *angle_rad, *segments)?
            }
            IrOp::Transform { child, matrix } => {
                let child = self.eval_node(arena, *child)?;
                let mut m = (*child).clone();
                m.transform(matrix);
                m
            }
            IrOp::Union(children) => {
                let mut inputs = Vec::with_capacity(children.len());
                for &cid in children {
                    inputs.push(self.eval_node(arena, cid)?);
                }
                csg_union_many(&inputs)
            }
            IrOp::Difference { base, subtract } => {
                let base_mesh = self.eval_node(arena, *base)?;
                let base_box = self.bounds.bounds(arena, *base)?;
                let mut subs = Vec::with_capacity(subtract.len());
                for &sid in subtract {
                    let sub_box = self.bounds.bounds(arena, sid)?;
                    let touches = match (base_box, sub_box) {
                        (Some(b), Some(s)) => b.intersects(&expand(&s, 1e-3)),
                        _ => false,
                    };
                    if !touches {
                        self.bounds_skips += 1;
                        continue;
                    }
                    subs.push(self.eval_node(arena, sid)?);
                }
                if subs.is_empty() {
                    self.cache.insert(node.hash, Arc::clone(&base_mesh));
                    return Ok(base_mesh);
                }
                csg_difference_many((*base_mesh).clone(), &subs)
            }
            IrOp::Intersection(children) => {
                if children.is_empty() {
                    return Ok(Arc::new(Mesh::default()));
                }
                let mut common: Option<Aabb> = None;
                let mut disjoint = false;
                for &cid in children {
                    match self.bounds.bounds(arena, cid)? {
                        None => disjoint = true,
                        Some(b) => {
                            common = match common {
                                None => Some(b),
                                Some(c) => {
                                    let i = intersect_aabb(&c, &b);
                                    if i.is_none() {
                                        disjoint = true;
                                    }
                                    i.or(Some(c))
                                }
                            }
                        }
                    }
                }
                if disjoint {
                    self.bounds_skips += 1;
                    Mesh::default()
                } else {
                    let mut iter = children.iter();
                    let first = *iter.next().expect("non-empty");
                    let mut acc = self.eval_node(arena, first)?;
                    for &cid in iter {
                        let next = self.eval_node(arena, cid)?;
                        acc = Arc::new(csg_intersection(&acc, &next));
                    }
                    (*acc).clone()
                }
            }
            IrOp::Hull(children) => {
                let mut inputs = Vec::with_capacity(children.len());
                for &cid in children {
                    inputs.push(self.eval_node(arena, cid)?);
                }
                csg_hull(&inputs)
            }
            IrOp::Sweep {
                profile,
                path,
                twist_rad,
                scale_end,
            } => sweep::sweep_from_ir(arena, *profile, *path, *twist_rad, *scale_end)?,
            IrOp::Loft {
                sections,
                zs,
                samples,
                smooth,
                steps,
            } => loft::loft_from_ir(arena, sections, zs, *samples, *smooth, *steps)?,
            IrOp::SweepGuide {
                profile,
                path,
                guide,
                twist_rad,
                scale_end,
            } => {
                sweep::sweep_from_ir_guided(arena, *profile, *path, *guide, *twist_rad, *scale_end)?
            }
            IrOp::LoftGuide {
                sections,
                zs,
                guide,
                samples,
                smooth,
                steps,
            } => loft::loft_from_ir_guided(arena, sections, zs, *guide, *samples, *smooth, *steps)?,
            IrOp::Patch {
                kind,
                curves,
                grid,
                rows,
                cols,
                thickness,
                u_steps,
                v_steps,
            } => patch::patch_from_ir(
                arena, *kind, curves, grid, *rows, *cols, *thickness, *u_steps, *v_steps,
            )?,
            IrOp::Thread {
                d,
                pitch,
                length,
                depth,
                internal,
                lead_in,
                segments,
            } => thread::thread_mesh(*d, *pitch, *length, *depth, *internal, *lead_in, *segments)?,
            IrOp::Heightmap {
                w,
                h,
                pixels,
                width,
                height,
                depth,
                base,
            } => patch::heightmap_mesh(*w, *h, pixels, *width, *height, *depth, *base)?,
            IrOp::Paint { child, rgba } => {
                let inner = self.eval_node(arena, *child)?;
                let mut m = (*inner).clone();
                m.set_all_regions(*rgba);
                m
            }
            IrOp::PaintDecal {
                child,
                shape,
                frame,
                rgba,
                depth,
            } => {
                let inner = self.eval_node(arena, *child)?;
                let reg = region::realize_region(arena, *shape)?;
                let mut m = (*inner).clone();
                paint::paint_decal_mesh(&mut m, &reg, *frame, *depth, *rgba);
                m
            }
            IrOp::PaintWhere {
                child,
                region,
                rgba,
            } => {
                let inner = self.eval_node(arena, *child)?;
                let sdf = field::Sdf::from_ir(arena, *region, &mut |n| self.eval_node(arena, n))?;
                let mask_bounds = field::field_extent(arena, *region).ok();
                let mut m = (*inner).clone();
                paint::paint_where_mesh(&mut m, &sdf, mask_bounds, *rgba);
                m
            }
            IrOp::PaintGradient {
                child,
                p0,
                p1,
                axis,
                use_axis,
                from,
                to,
            } => {
                let inner = self.eval_node(arena, *child)?;
                let mut m = (*inner).clone();
                paint::paint_gradient_mesh(&mut m, *p0, *p1, *axis, *use_axis, *from, *to);
                m
            }
            IrOp::PaintByNormal {
                child,
                dir,
                cos_angle,
                rgba,
            } => {
                let inner = self.eval_node(arena, *child)?;
                let mut m = (*inner).clone();
                paint::paint_by_normal_mesh(&mut m, *dir, *cos_angle, *rgba);
                m
            }
            IrOp::PaintCurvature {
                child,
                threshold,
                convex,
                rgba,
            } => {
                let inner = self.eval_node(arena, *child)?;
                let mut m = (*inner).clone();
                paint::paint_curvature_mesh(&mut m, *threshold, *convex, *rgba);
                m
            }
            IrOp::PaintTexture {
                child,
                kind,
                scale,
                seed,
                from,
                to,
            } => {
                let inner = self.eval_node(arena, *child)?;
                let mut m = (*inner).clone();
                paint::paint_texture_mesh(&mut m, *kind, *scale, *seed, *from, *to);
                m
            }
            IrOp::Refine { child, max_edge } => {
                const REFINE_CAP: usize = 2_000_000;
                let inner = self.eval_node(arena, *child)?;
                let mut m = (*inner).clone();
                m.refine(*max_edge, REFINE_CAP).map_err(|_| {
                    KernelError::InvalidDimensions(
                        "refine: `max_edge` is too small (triangle cap or no convergence)",
                    )
                })?;
                m
            }
            IrOp::Smooth {
                child,
                iterations,
                lambda,
                taubin,
                preserve_edges,
                angle,
            } => {
                let inner = self.eval_node(arena, *child)?;
                let mut m = (*inner).clone();
                m.smooth(
                    *iterations,
                    *lambda,
                    *taubin != 0,
                    *preserve_edges != 0,
                    *angle,
                )
                .map_err(|_| {
                    KernelError::InvalidDimensions("smooth: `lambda` must be in (0, 1]")
                })?;
                m
            }
            IrOp::Simplify { child, tolerance } => {
                let inner = self.eval_node(arena, *child)?;
                let mut m = (*inner).clone();
                m.simplify(*tolerance).map_err(|_| {
                    KernelError::InvalidDimensions(
                        "simplify: `tolerance` is too large, the clustered mesh is no longer a valid solid",
                    )
                })?;
                m
            }
            IrOp::FToSolid { .. } => {
                let (m, dropped) = field::realize_field_solid_counted_with(
                    arena,
                    id,
                    field::HARD_MAX_CELLS,
                    &mut |n| self.eval_node(arena, n),
                )?;
                self.dropped_components += dropped as u64;
                m
            }
            other => {
                return Err(unsupported_error(other));
            }
        };

        if let Some(&region) = self.paint.get(&node.hash) {
            mesh.set_all_regions(region);
        }
        let mesh = Arc::new(mesh);
        self.cache.insert(node.hash, Arc::clone(&mesh));
        Ok(mesh)
    }
}

impl GeometryKernel for FallbackMeshKernel {
    fn backend_name(&self) -> &'static str {
        "fallback-bsp-rust"
    }

    fn set_region(&mut self, hash: IrHash, region: u32) {
        if region == 0 {
            self.paint.remove(&hash);
        } else {
            self.paint.insert(hash, region);
        }
    }

    fn stats(&self) -> KernelStats {
        FallbackMeshKernel::stats(self)
    }

    fn evaluate(&mut self, arena: &IrArena, root: NodeId) -> Result<Arc<Mesh>, KernelError> {
        let _p = trace::Phase::new("kernel.evaluate");
        let before = csg::counters::snapshot();
        let out = self.eval_node(arena, root);
        self.csg.accumulate(csg::counters::snapshot().since(before));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sloth_ir::Mat4;

    const PLANE_TEST_BUDGET: u64 = 180_000;
    const BSP_POLYGON_BUDGET: u64 = 1_000;

    #[test]
    fn milestone_m1_drilled_cube_is_closed_manifold() {
        let mut arena = IrArena::new();
        let cube = arena.box3(20.0, 20.0, 10.0, true);
        let hole = arena.cylinder(4.0, 4.0, 14.0, 24, true);
        let drilled = arena.difference(cube, vec![hole]);

        let mut kernel = FallbackMeshKernel::new();
        let mut mesh = kernel
            .evaluate_owned(&arena, drilled)
            .expect("eval drilled cube");
        mesh.place_on_bed_centered();
        mesh.canonicalize();

        let chk = mesh.check_manifold();
        assert!(
            chk.is_closed_manifold,
            "expected closed 2-manifold, got {:?}",
            chk
        );
        let vol = mesh.volume_mm3();
        assert!((vol - 3497.35).abs() < 25.0, "unexpected volume: {vol}");
    }

    #[test]
    fn hull_of_three_cylinders_is_closed_manifold() {
        let mut arena = IrArena::new();
        let c0 = arena.cylinder(2.0, 2.0, 4.0, 16, true);
        let c1 = arena.transform(c0, Mat4::translation(20.0, 0.0, 0.0));
        let c2 = arena.transform(c0, Mat4::translation(0.0, 20.0, 0.0));
        let hull_node = arena.intern(IrOp::Hull(vec![c0, c1, c2]));

        let mut kernel = FallbackMeshKernel::new();
        let mut mesh = kernel.evaluate_owned(&arena, hull_node).expect("eval hull");
        mesh.canonicalize();

        let chk = mesh.check_manifold();
        assert!(
            chk.is_closed_manifold,
            "expected closed 2-manifold hull, got {:?}",
            chk
        );
        assert!(mesh.volume_mm3() > 800.0);
    }

    fn drilled_plate(arena: &mut IrArena, nx: usize, ny: usize, far: usize) -> NodeId {
        let plate = arena.box3(10.0 * nx as f64 + 10.0, 10.0 * ny as f64 + 10.0, 5.0, true);
        let hole = arena.cylinder(2.0, 2.0, 8.0, 16, true);
        let mut cutters = Vec::new();
        for i in 0..nx {
            for j in 0..ny {
                let x = (i as f64 - (nx as f64 - 1.0) / 2.0) * 10.0;
                let y = (j as f64 - (ny as f64 - 1.0) / 2.0) * 10.0;
                cutters.push(arena.transform(hole, Mat4::translation(x, y, 0.0)));
            }
        }
        for k in 0..far {
            let x = 500.0 + 20.0 * k as f64;
            cutters.push(arena.transform(hole, Mat4::translation(x, 0.0, 0.0)));
        }
        arena.difference(plate, cutters)
    }

    fn canonical(mesh: &Mesh) -> Mesh {
        let mut m = mesh.clone();
        m.canonicalize();
        m
    }

    #[test]
    fn analytic_bounds_match_mesh_aabb_for_primitives_and_transforms() {
        let mut arena = IrArena::new();
        let nodes = [
            arena.box3(3.0, 4.0, 5.0, false),
            arena.box3(3.0, 4.0, 5.0, true),
            arena.cylinder(2.0, 1.0, 6.0, 7, true),
            arena.cylinder(2.0, 2.0, 6.0, 24, false),
            arena.sphere(3.0, 10),
            arena.intern(IrOp::Torus {
                major_r: 5.0,
                minor_r: 1.0,
                major_segments: 12,
                minor_segments: 7,
            }),
            arena.intern(IrOp::Polyhedron {
                vertices: vec![
                    [0.0, 0.0, 0.0],
                    [10.0, 0.0, 0.0],
                    [0.0, 10.0, 0.0],
                    [0.0, 0.0, 10.0],
                ],
                triangles: vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]],
            }),
        ];
        let mut all = nodes.to_vec();
        for &n in &nodes {
            all.push(arena.transform(n, Mat4::translation(1.0, -2.0, 3.0)));
            all.push(arena.transform(n, Mat4::scale(2.0, 1.0, 0.5)));
        }
        let u = arena.union(vec![nodes[0], all[8]]);
        all.push(u);

        let mut k = FallbackMeshKernel::new();
        for id in all {
            let mesh = k.evaluate(&arena, id).unwrap();
            let got = analytic_bounds(&arena, id).unwrap().expect("non-empty");
            assert_eq!(got, mesh.aabb(), "bbox mismatch for node {id:?}");
        }
    }

    #[test]
    fn analytic_bounds_difference_is_base_and_intersection_is_upper_bound() {
        let mut arena = IrArena::new();
        let base = arena.box3(10.0, 10.0, 10.0, true);
        let cut = arena.box3(4.0, 40.0, 4.0, true);
        let diff = arena.difference(base, vec![cut]);
        assert_eq!(
            analytic_bounds(&arena, diff).unwrap(),
            analytic_bounds(&arena, base).unwrap()
        );
        let far = arena.transform(base, Mat4::translation(100.0, 0.0, 0.0));
        let inter = arena.intersection(vec![base, far]);
        assert_eq!(analytic_bounds(&arena, inter).unwrap(), None);
        let touching = arena.intersection(vec![base, cut]);
        let b = analytic_bounds(&arena, touching).unwrap().unwrap();
        assert_eq!((b.min.x, b.max.x, b.min.y, b.max.y), (-2.0, 2.0, -5.0, 5.0));
    }

    #[test]
    fn analytic_bounds_report_same_errors_as_mesh_kernel() {
        let mut arena = IrArena::new();
        let bad = arena.box3(0.0, 1.0, 1.0, false);
        let fillet = arena.intern(IrOp::Chamfer {
            child: arena.nodes()[0].id,
            distance: 1.0,
        });
        let mut k = FallbackMeshKernel::new();
        for id in [bad, fillet] {
            assert_eq!(
                analytic_bounds(&arena, id).unwrap_err(),
                k.evaluate(&arena, id).unwrap_err()
            );
        }
    }

    #[test]
    fn far_cutters_cost_no_boolean_and_no_tessellation() {
        let mut arena = IrArena::new();
        let root = drilled_plate(&mut arena, 2, 2, 6);
        let mut k = FallbackMeshKernel::new();
        k.evaluate(&arena, root).unwrap();
        let st = k.stats();
        assert_eq!(
            st.bounds_skips, 6,
            "i 6 tagli lontani vanno scartati col bbox analitico"
        );
        assert_eq!(st.csg.booleans, 1, "i 4 fori disgiunti = un solo batch");
        assert_eq!(st.cache_misses, 1 + 1 + 4 + 1);
    }

    #[test]
    fn boolean_work_stays_under_budget() {
        let mut arena = IrArena::new();
        let root = drilled_plate(&mut arena, 4, 3, 4);
        let mut k = FallbackMeshKernel::new();
        k.evaluate(&arena, root).unwrap();
        let st = k.stats();
        assert!(st.csg.booleans <= 1, "booleane: {}", st.csg.booleans);
        assert!(
            st.csg.plane_tests <= PLANE_TEST_BUDGET,
            "test piano-poligono: {} > {PLANE_TEST_BUDGET}",
            st.csg.plane_tests
        );
        assert!(
            st.csg.bsp_polygons <= BSP_POLYGON_BUDGET,
            "{}",
            st.csg.bsp_polygons
        );
    }

    #[test]
    fn evaluation_is_deterministic_and_shares_cache_by_hash() {
        let mut arena = IrArena::new();
        let root = drilled_plate(&mut arena, 3, 2, 1);

        let mut k1 = FallbackMeshKernel::new();
        let m1 = k1.evaluate(&arena, root).unwrap();
        let again = k1.evaluate(&arena, root).unwrap();
        assert!(
            Arc::ptr_eq(&m1, &again),
            "seconda valutazione = stessa mesh condivisa"
        );

        let mut k2 = FallbackMeshKernel::new();
        let m2 = k2.evaluate(&arena, root).unwrap();
        assert_eq!(*m1, *m2);
        assert_eq!(canonical(&m1), canonical(&m2));

        let frozen = k1.freeze();
        assert!(!frozen.is_empty());
        let mut arena2 = IrArena::new();
        let _padding = arena2.sphere(1.0, 8);
        let root2 = drilled_plate(&mut arena2, 3, 2, 1);
        assert_ne!(root, root2);
        let mut k3 = FallbackMeshKernel::with_frozen(frozen.clone());
        let m3 = k3.evaluate(&arena2, root2).unwrap();
        assert_eq!(*m1, *m3);
        let st = k3.stats();
        assert_eq!(st.cache_misses, 0);
        assert_eq!(st.frozen_hits, 1);
        assert_eq!(st.csg.booleans, 0);
    }

    #[test]
    fn parallel_artifacts_over_frozen_cache_are_byte_identical() {
        let mut arena = IrArena::new();
        let shared = drilled_plate(&mut arena, 2, 2, 0);
        let mut globals = FallbackMeshKernel::new();
        globals.evaluate(&arena, shared).unwrap();
        let frozen = globals.freeze();

        let results: Vec<Mesh> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    let frozen = frozen.clone();
                    let arena = &arena;
                    s.spawn(move || {
                        let mut k = FallbackMeshKernel::with_frozen(frozen);
                        let t = arena_transform(arena, shared);
                        canonical(&k.evaluate(&t.0, t.1).unwrap())
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for r in &results[1..] {
            assert_eq!(*r, results[0]);
        }
    }

    fn arena_transform(arena: &IrArena, shared: NodeId) -> (IrArena, NodeId) {
        let mut a = arena.clone();
        let t = a.transform(shared, Mat4::translation(5.0, 0.0, 0.0));
        (a, t)
    }

    #[test]
    fn k_operand_union_of_overlapping_solids_is_closed_manifold() {
        let mut arena = IrArena::new();
        let b = arena.box3(10.0, 10.0, 4.0, true);
        let parts: Vec<NodeId> = (0..5)
            .map(|i| arena.transform(b, Mat4::translation(i as f64 * 6.0, 0.0, 0.0)))
            .collect();
        let u = arena.union(parts);
        let mut k = FallbackMeshKernel::new();
        let m = canonical(&k.evaluate(&arena, u).unwrap());
        assert!(m.check_manifold().is_closed_manifold);
        assert!((m.volume_mm3() - 1360.0).abs() < 1e-3, "{}", m.volume_mm3());
        assert!(k.stats().csg.booleans <= 4);
    }

    #[test]
    fn touching_boxes_count_coplanar_hits() {
        let mut arena = IrArena::new();
        let a = arena.box3(10.0, 10.0, 10.0, false);
        let b = arena.transform(a, Mat4::translation(10.0, 0.0, 0.0));
        let u = arena.union(vec![a, b]);
        let mut k = FallbackMeshKernel::new();
        k.evaluate(&arena, u).unwrap();
        assert!(k.stats().csg.coplanar_hits > 0);
    }

    #[test]
    fn trait_stats_exposes_fallback_counters() {
        let mut arena = IrArena::new();
        let a = arena.box3(10.0, 10.0, 10.0, true);
        let b = arena.transform(a, Mat4::translation(5.0, 0.0, 0.0));
        let u = arena.union(vec![a, b]);
        let mut k = FallbackMeshKernel::new();
        k.evaluate(&arena, u).unwrap();
        let dynk: &dyn GeometryKernel = &k;
        assert!(dynk.stats().csg.booleans > 0, "stats via dyn a zero");
    }

    #[test]
    fn shape2_node_as_solid_is_not_solid_error() {
        let mut arena = IrArena::new();
        let r = sloth_geom2::Region::polygon(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], &[]).unwrap();
        let n = arena.shape2(r);
        let mut k = FallbackMeshKernel::new();
        assert!(matches!(
            k.evaluate(&arena, n),
            Err(KernelError::NotSolid("shape2"))
        ));
    }

    // ---- M-39a: regioni per triangolo nel fallback BSP ----
    use crate::csg::{csg_difference, csg_intersection, csg_union};

    fn colored_box(x: f64, y: f64, z: f64, at: f64, region: u32) -> Mesh {
        let mut m = tessellate_box(x, y, z, true);
        m.transform(&Mat4::translation(at, 0.0, 0.0));
        m.set_all_regions(region);
        m
    }

    #[test]
    fn m39_uncolored_meshes_carry_no_regions() {
        let a = tessellate_box(10.0, 10.0, 10.0, true);
        let mut b = tessellate_box(10.0, 10.0, 10.0, true);
        b.transform(&Mat4::translation(5.0, 0.0, 0.0));
        let u = csg_union(&a, &b);
        assert!(u.regions.is_empty());
        assert!(canonical(&u).regions.is_empty());
    }

    #[test]
    fn m39_union_keeps_both_regions_and_total_area() {
        let a = colored_box(10.0, 10.0, 10.0, 0.0, 1);
        let b = colored_box(10.0, 10.0, 10.0, 5.0, 2);
        let u = canonical(&csg_union(&a, &b));
        assert_eq!(u.regions.len(), u.triangles.len());
        let (a1, a2) = (u.area_of_region(1), u.area_of_region(2));
        assert!(a1 > 100.0 && a2 > 100.0, "{a1} {a2}");
        assert!((a1 + a2 - u.area_mm2()).abs() < 1e-6);
        assert!(u.check_manifold().is_closed_manifold);
    }

    #[test]
    fn m39_difference_cut_faces_take_tool_region() {
        let body = colored_box(20.0, 20.0, 10.0, 0.0, 1);
        let mut tool = tessellate_cylinder(4.0, 4.0, 14.0, 24, true);
        tool.set_all_regions(2);
        let d = canonical(&csg_difference(&body, &tool));
        let perimeter = 24.0 * 2.0 * 4.0 * (std::f64::consts::PI / 24.0).sin();
        let expected = perimeter * 10.0;
        let cut = d.area_of_region(2);
        assert!(
            (cut - expected).abs() / expected < 0.02,
            "{cut} vs {expected}"
        );
        assert_eq!(d.regions.len(), d.triangles.len());
    }

    #[test]
    fn m39_intersection_keeps_both_regions() {
        let a = colored_box(10.0, 10.0, 10.0, 0.0, 1);
        let b = colored_box(10.0, 10.0, 10.0, 5.0, 2);
        let i = canonical(&csg_intersection(&a, &b));
        assert!(i.area_of_region(1) > 10.0 && i.area_of_region(2) > 10.0);
    }

    #[test]
    fn m39_canonicalize_pairs_triangles_with_regions() {
        let a = colored_box(10.0, 10.0, 10.0, 0.0, 1);
        let b = colored_box(10.0, 10.0, 10.0, 5.0, 2);
        let raw = csg_union(&a, &b);
        let (r1, r2) = (raw.area_of_region(1), raw.area_of_region(2));
        let c = canonical(&raw);
        assert!((c.area_of_region(1) - r1).abs() < 1e-3);
        assert!((c.area_of_region(2) - r2).abs() < 1e-3);
    }

    #[test]
    fn m39_geometry_is_identical_with_and_without_regions() {
        let plain_a = tessellate_box(10.0, 10.0, 10.0, true);
        let mut plain_b = tessellate_box(10.0, 10.0, 10.0, true);
        plain_b.transform(&Mat4::translation(5.0, 0.0, 0.0));
        let plain = canonical(&csg_union(&plain_a, &plain_b));
        let col = canonical(&csg_union(
            &colored_box(10.0, 10.0, 10.0, 0.0, 1),
            &colored_box(10.0, 10.0, 10.0, 5.0, 2),
        ));
        assert_eq!(plain.vertices, col.vertices);
        assert_eq!(plain.triangles, col.triangles);
    }
    #[test]
    fn m39_kernel_paint_survives_transform_and_union() {
        let mut arena = IrArena::new();
        let a = arena.box3(10.0, 10.0, 10.0, true);
        let b0 = arena.box3(8.0, 8.0, 8.0, true);
        let b = arena.transform(b0, Mat4::translation(5.0, 0.0, 0.0));
        let u = arena.union(vec![a, b]);
        let mut k = FallbackMeshKernel::new();
        k.set_region(arena.hash_of(a), 1);
        k.set_region(arena.hash_of(b0), 2);
        let m = canonical(&k.evaluate(&arena, u).unwrap());
        assert!(m.area_of_region(1) > 100.0);
        assert!(m.area_of_region(2) > 100.0);
        assert!((m.area_of_region(1) + m.area_of_region(2) - m.area_mm2()).abs() < 1e-6);
        assert!(m.check_manifold().is_closed_manifold);
    }
    #[test]
    fn m40_paint_node_colors_without_changing_geometry() {
        let mut arena = IrArena::new();
        let a = arena.box3(10.0, 10.0, 10.0, true);
        let red = 0xFF00_00FFu32;
        let pa = arena.paint(a, red).unwrap();
        let mut k = FallbackMeshKernel::new();
        let plain = canonical(&k.evaluate(&arena, a).unwrap());
        let col = canonical(&k.evaluate(&arena, pa).unwrap());
        assert_eq!(plain.vertices, col.vertices);
        assert_eq!(plain.triangles, col.triangles);
        assert!(plain.regions.is_empty());
        assert!((col.area_of_region(red) - col.area_mm2()).abs() < 1e-9);
    }

    #[test]
    fn m40_two_colors_on_a_shared_child_survive_union() {
        let (red, blue) = (0xFF00_00FFu32, 0x0000_FFFFu32);
        let mut arena = IrArena::new();
        let a = arena.box3(10.0, 10.0, 10.0, true);
        let t = arena.transform(a, Mat4::translation(6.0, 0.0, 0.0));
        let pa = arena.paint(a, red).unwrap();
        let pb = arena.paint(t, blue).unwrap();
        let u = arena.union(vec![pa, pb]);
        let mut k = FallbackMeshKernel::new();
        let m = canonical(&k.evaluate(&arena, u).unwrap());
        assert!(m.area_of_region(red) > 100.0);
        assert!(m.area_of_region(blue) > 100.0);
        assert!((m.area_of_region(red) + m.area_of_region(blue) - m.area_mm2()).abs() < 1e-6);
        assert!(m.check_manifold().is_closed_manifold);
    }

    #[test]
    fn m40_paint_bounds_equal_child_bounds() {
        let mut arena = IrArena::new();
        let a = arena.box3(3.0, 4.0, 5.0, false);
        let pa = arena.paint(a, 0x1020_30FF).unwrap();
        assert_eq!(
            analytic_bounds(&arena, pa).unwrap(),
            analytic_bounds(&arena, a).unwrap()
        );
    }
    #[test]
    #[ignore = "stampa le metriche per tarare le soglie: cargo test boolean_work_report -- --ignored --nocapture"]
    fn boolean_work_report() {
        let mut arena = IrArena::new();
        let root = drilled_plate(&mut arena, 4, 3, 4);
        let mut k = FallbackMeshKernel::new();
        k.evaluate(&arena, root).unwrap();
        eprintln!("{:?}", k.stats());
    }
}
