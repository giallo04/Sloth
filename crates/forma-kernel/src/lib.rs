//! Kernel geometrico e tassellazione per Forma (M-07, §20 fallback nativo).

pub mod csg;
pub mod mesh;
pub mod primitives;

pub use mesh::{Aabb, ManifoldCheck, Mesh, MeshStats, Vec3};

use csg::{csg_difference_many, csg_hull, csg_intersection, csg_union_many};
use forma_ir::{IrArena, IrHash, IrOp, NodeId};
use primitives::{tessellate_box, tessellate_cylinder, tessellate_sphere, tessellate_torus};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum KernelError {
    InvalidDimensions(&'static str),
    UnsupportedOp(&'static str),
    NonManifoldResult(ManifoldCheck),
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
    fn evaluate(&mut self, arena: &IrArena, root: NodeId) -> Result<Mesh, KernelError>;
}

/// Kernel CSG puro Rust con caching automatico tramite `IrHash` BLAKE3.
#[derive(Debug, Default)]
pub struct FallbackMeshKernel {
    cache: HashMap<IrHash, Mesh>,
    pub cache_hits: u64,
    pub cache_misses: u64,
}

impl FallbackMeshKernel {
    pub fn new() -> Self {
        Self::default()
    }

    fn eval_node(&mut self, arena: &IrArena, id: NodeId) -> Result<Mesh, KernelError> {
        let node = arena.get(id);
        if let Some(cached) = self.cache.get(&node.hash) {
            self.cache_hits += 1;
            return Ok(cached.clone());
        }
        self.cache_misses += 1;

        let mesh = match &node.op {
            IrOp::Box { x, y, z, center } => {
                if *x <= 0.0 || *y <= 0.0 || *z <= 0.0 {
                    return Err(KernelError::InvalidDimensions("box dimensions must be > 0"));
                }
                tessellate_box(*x, *y, *z, *center)
            }
            IrOp::Cylinder {
                r_bottom,
                r_top,
                h,
                segments,
                center,
            } => {
                if *h <= 0.0
                    || *r_bottom < 0.0
                    || *r_top < 0.0
                    || (*r_bottom == 0.0 && *r_top == 0.0)
                {
                    return Err(KernelError::InvalidDimensions(
                        "cylinder height and at least one radius must be > 0",
                    ));
                }
                tessellate_cylinder(*r_bottom, *r_top, *h, *segments, *center)
            }
            IrOp::Sphere { r, segments } => {
                if *r <= 0.0 {
                    return Err(KernelError::InvalidDimensions("sphere radius must be > 0"));
                }
                tessellate_sphere(*r, *segments)
            }
            IrOp::Torus {
                major_r,
                minor_r,
                major_segments,
                minor_segments,
            } => {
                if *major_r <= 0.0 || *minor_r <= 0.0 {
                    return Err(KernelError::InvalidDimensions("torus radii must be > 0"));
                }
                tessellate_torus(*major_r, *minor_r, *major_segments, *minor_segments)
            }
            IrOp::Transform { child, matrix } => {
                let mut m = self.eval_node(arena, *child)?;
                m.transform(matrix);
                m
            }
            IrOp::Union(children) => {
                let mut inputs = Vec::with_capacity(children.len());
                for &cid in children {
                    inputs.push(self.eval_node(arena, cid)?);
                }
                csg_union_many(inputs)
            }
            IrOp::Difference { base, subtract } => {
                let acc = self.eval_node(arena, *base)?;
                let mut subs = Vec::with_capacity(subtract.len());
                for &sid in subtract {
                    subs.push(self.eval_node(arena, sid)?);
                }
                csg_difference_many(acc, subs)
            }
            IrOp::Intersection(children) => {
                let mut iter = children.iter();
                let Some(&first) = iter.next() else {
                    return Ok(Mesh::default());
                };
                let mut acc = self.eval_node(arena, first)?;
                for &cid in iter {
                    let next = self.eval_node(arena, cid)?;
                    acc = csg_intersection(&acc, &next);
                }
                acc
            }
            IrOp::Hull(children) => {
                let mut inputs = Vec::with_capacity(children.len());
                for &cid in children {
                    inputs.push(self.eval_node(arena, cid)?);
                }
                csg_hull(&inputs)
            }
            IrOp::Extrude { .. } => return Err(KernelError::UnsupportedOp("extrude")),
            IrOp::Revolve { .. } => return Err(KernelError::UnsupportedOp("revolve")),
            IrOp::Fillet { .. } => return Err(KernelError::UnsupportedOp("fillet")),
            IrOp::Chamfer { .. } => return Err(KernelError::UnsupportedOp("chamfer")),
            IrOp::Shell { .. } => return Err(KernelError::UnsupportedOp("shell")),
            IrOp::Offset { .. } => return Err(KernelError::UnsupportedOp("offset")),
        };

        self.cache.insert(node.hash, mesh.clone());
        Ok(mesh)
    }
}

impl GeometryKernel for FallbackMeshKernel {
    fn backend_name(&self) -> &'static str {
        "fallback-bsp-rust"
    }

    fn evaluate(&mut self, arena: &IrArena, root: NodeId) -> Result<Mesh, KernelError> {
        self.eval_node(arena, root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forma_ir::Mat4;

    #[test]
    fn milestone_m1_drilled_cube_is_closed_manifold() {
        let mut arena = IrArena::new();
        let cube = arena.box3(20.0, 20.0, 10.0, true);
        let hole = arena.cylinder(4.0, 4.0, 14.0, 24, true);
        let drilled = arena.difference(cube, vec![hole]);

        let mut kernel = FallbackMeshKernel::new();
        let mut mesh = kernel.evaluate(&arena, drilled).expect("eval drilled cube");
        mesh.place_on_bed_centered();
        mesh.canonicalize();

        let chk = mesh.check_manifold();
        assert!(
            chk.is_closed_manifold,
            "expected closed 2-manifold, got {:?}",
            chk
        );
        // Volume atteso: 20*20*10 - pi*4^2*10 ~= 4000 - 502.65 = 3497.35 mm^3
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
        let mut mesh = kernel.evaluate(&arena, hull_node).expect("eval hull");
        mesh.canonicalize();

        let chk = mesh.check_manifold();
        assert!(
            chk.is_closed_manifold,
            "expected closed 2-manifold hull, got {:?}",
            chk
        );
        assert!(mesh.volume_mm3() > 800.0);
    }
}
