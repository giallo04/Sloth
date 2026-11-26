//! Nodi dell'Intermediate Representation geometrica (CSG DAG) di Forma (M-06).

use crate::hash::{IrHash, IrHasher};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub u32);

/// Matrice affine 4x4 row-major (trasformazione rigida/scala nello spazio 3D in mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Mat4(pub [f64; 16]);

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4([
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);

    pub fn translation(x: f64, y: f64, z: f64) -> Self {
        Mat4([
            1.0, 0.0, 0.0, x, //
            0.0, 1.0, 0.0, y, //
            0.0, 0.0, 1.0, z, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    pub fn scale(x: f64, y: f64, z: f64) -> Self {
        Mat4([
            x, 0.0, 0.0, 0.0, //
            0.0, y, 0.0, 0.0, //
            0.0, 0.0, z, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    /// Prodotto matriciale `self * other` (row-major).
    pub fn mul(&self, other: &Mat4) -> Self {
        let a = &self.0;
        let b = &other.0;
        let mut out = [0.0; 16];
        for r in 0..4 {
            let row = r * 4;
            for c in 0..4 {
                out[row + c] = a[row] * b[c]
                    + a[row + 1] * b[4 + c]
                    + a[row + 2] * b[8 + c]
                    + a[row + 3] * b[12 + c];
            }
        }
        Mat4(out)
    }
}

/// Operazione geometrica canonica (valori in `mm` e `rad`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IrOp {
    /// Parallelepipedo centrato o ancorato con dimensioni `(x, y, z)` in mm.
    Box {
        x: f64,
        y: f64,
        z: f64,
        center: bool,
    },
    /// Cilindro/tronco di cono lungo Z con raggi `r_bottom`, `r_top` e altezza `h` in mm.
    Cylinder {
        r_bottom: f64,
        r_top: f64,
        h: f64,
        segments: u32,
        center: bool,
    },
    /// Sfera di raggio `r` in mm.
    Sphere { r: f64, segments: u32 },
    /// Toro con raggio maggiore e minore in mm.
    Torus {
        major_r: f64,
        minor_r: f64,
        major_segments: u32,
        minor_segments: u32,
    },
    /// Estrusione lineare lungo Z di un profilo 2D/solido planare.
    Extrude {
        profile: NodeId,
        height: f64,
        twist_rad: f64,
        scale_top: [f64; 2],
    },
    /// Rivoluzione attorno all'asse Z.
    Revolve {
        profile: NodeId,
        angle_rad: f64,
        segments: u32,
    },
    /// Unione booleana (commutativa: figli ordinati per `IrHash` nell'arena).
    Union(Vec<NodeId>),
    /// Differenza booleana (`base \ subtract`).
    Difference { base: NodeId, subtract: Vec<NodeId> },
    /// Intersezione booleana (commutativa: figli ordinati per `IrHash` nell'arena).
    Intersection(Vec<NodeId>),
    /// Inviluppo convesso (convex hull).
    Hull(Vec<NodeId>),
    /// Trasformazione affine 4x4.
    Transform { child: NodeId, matrix: Mat4 },
    /// Raccordo (fillet) sugli spigoli.
    Fillet { child: NodeId, radius: f64 },
    /// Smusso (chamfer) sugli spigoli.
    Chamfer { child: NodeId, distance: f64 },
    /// Svuotamento (shell) con spessore parete in mm.
    Shell { child: NodeId, thickness: f64 },
    /// Offset 3D uniforme.
    Offset { child: NodeId, delta: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrNode {
    pub id: NodeId,
    pub hash: IrHash,
    pub op: IrOp,
}

impl IrOp {
    /// Visita i figli in ordine fisso (quello di dichiarazione).
    pub fn for_each_child(&self, mut f: impl FnMut(NodeId)) {
        match self {
            IrOp::Box { .. } | IrOp::Cylinder { .. } | IrOp::Sphere { .. } | IrOp::Torus { .. } => {
            }
            IrOp::Extrude { profile, .. } | IrOp::Revolve { profile, .. } => f(*profile),
            IrOp::Union(c) | IrOp::Intersection(c) | IrOp::Hull(c) => c.iter().for_each(|&x| f(x)),
            IrOp::Difference { base, subtract } => {
                f(*base);
                subtract.iter().for_each(|&x| f(x));
            }
            IrOp::Transform { child, .. }
            | IrOp::Fillet { child, .. }
            | IrOp::Chamfer { child, .. }
            | IrOp::Shell { child, .. }
            | IrOp::Offset { child, .. } => f(*child),
        }
    }

    /// Riscrive gli id dei figli (senza toccare l'ordine, quindi senza alterare l'hash).
    pub fn map_children(&mut self, mut f: impl FnMut(NodeId) -> NodeId) {
        match self {
            IrOp::Box { .. } | IrOp::Cylinder { .. } | IrOp::Sphere { .. } | IrOp::Torus { .. } => {
            }
            IrOp::Extrude { profile, .. } | IrOp::Revolve { profile, .. } => *profile = f(*profile),
            IrOp::Union(c) | IrOp::Intersection(c) | IrOp::Hull(c) => {
                c.iter_mut().for_each(|x| *x = f(*x))
            }
            IrOp::Difference { base, subtract } => {
                *base = f(*base);
                subtract.iter_mut().for_each(|x| *x = f(*x));
            }
            IrOp::Transform { child, .. }
            | IrOp::Fillet { child, .. }
            | IrOp::Chamfer { child, .. }
            | IrOp::Shell { child, .. }
            | IrOp::Offset { child, .. } => *child = f(*child),
        }
    }

    pub fn compute_hash<F>(&self, child_hash: F) -> IrHash
    where
        F: Fn(NodeId) -> IrHash,
    {
        match self {
            IrOp::Box { x, y, z, center } => {
                let mut h = IrHasher::new("Box");
                h.update_f64(*x);
                h.update_f64(*y);
                h.update_f64(*z);
                h.update_bool(*center);
                h.finalize()
            }
            IrOp::Cylinder {
                r_bottom,
                r_top,
                h: height,
                segments,
                center,
            } => {
                let mut h = IrHasher::new("Cylinder");
                h.update_f64(*r_bottom);
                h.update_f64(*r_top);
                h.update_f64(*height);
                h.update_u32(*segments);
                h.update_bool(*center);
                h.finalize()
            }
            IrOp::Sphere { r, segments } => {
                let mut h = IrHasher::new("Sphere");
                h.update_f64(*r);
                h.update_u32(*segments);
                h.finalize()
            }
            IrOp::Torus {
                major_r,
                minor_r,
                major_segments,
                minor_segments,
            } => {
                let mut h = IrHasher::new("Torus");
                h.update_f64(*major_r);
                h.update_f64(*minor_r);
                h.update_u32(*major_segments);
                h.update_u32(*minor_segments);
                h.finalize()
            }
            IrOp::Extrude {
                profile,
                height,
                twist_rad,
                scale_top,
            } => {
                let mut h = IrHasher::new("Extrude");
                h.update_hash(&child_hash(*profile));
                h.update_f64(*height);
                h.update_f64(*twist_rad);
                h.update_f64_slice(scale_top);
                h.finalize()
            }
            IrOp::Revolve {
                profile,
                angle_rad,
                segments,
            } => {
                let mut h = IrHasher::new("Revolve");
                h.update_hash(&child_hash(*profile));
                h.update_f64(*angle_rad);
                h.update_u32(*segments);
                h.finalize()
            }
            IrOp::Union(children) => {
                let mut h = IrHasher::new("Union");
                h.update_u32(children.len() as u32);
                for &id in children {
                    h.update_hash(&child_hash(id));
                }
                h.finalize()
            }
            IrOp::Difference { base, subtract } => {
                let mut h = IrHasher::new("Difference");
                h.update_hash(&child_hash(*base));
                h.update_u32(subtract.len() as u32);
                for &id in subtract {
                    h.update_hash(&child_hash(id));
                }
                h.finalize()
            }
            IrOp::Intersection(children) => {
                let mut h = IrHasher::new("Intersection");
                h.update_u32(children.len() as u32);
                for &id in children {
                    h.update_hash(&child_hash(id));
                }
                h.finalize()
            }
            IrOp::Hull(children) => {
                let mut h = IrHasher::new("Hull");
                h.update_u32(children.len() as u32);
                for &id in children {
                    h.update_hash(&child_hash(id));
                }
                h.finalize()
            }
            IrOp::Transform { child, matrix } => {
                let mut h = IrHasher::new("Transform");
                h.update_hash(&child_hash(*child));
                h.update_f64_slice(&matrix.0);
                h.finalize()
            }
            IrOp::Fillet { child, radius } => {
                let mut h = IrHasher::new("Fillet");
                h.update_hash(&child_hash(*child));
                h.update_f64(*radius);
                h.finalize()
            }
            IrOp::Chamfer { child, distance } => {
                let mut h = IrHasher::new("Chamfer");
                h.update_hash(&child_hash(*child));
                h.update_f64(*distance);
                h.finalize()
            }
            IrOp::Shell { child, thickness } => {
                let mut h = IrHasher::new("Shell");
                h.update_hash(&child_hash(*child));
                h.update_f64(*thickness);
                h.finalize()
            }
            IrOp::Offset { child, delta } => {
                let mut h = IrHasher::new("Offset");
                h.update_hash(&child_hash(*child));
                h.update_f64(*delta);
                h.finalize()
            }
        }
    }
}
