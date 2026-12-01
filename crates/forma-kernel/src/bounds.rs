//! Bounding box analitico dall'IR, senza tassellare né eseguire booleane (O(nodi)).
//!
//! Semantica (da riportare nella spec, perché alcune regole sono *limiti superiori*):
//!
//! | Nodo           | Regola                                   | Precisione                      |
//! |----------------|------------------------------------------|---------------------------------|
//! | primitive      | estremi dei vertici tassellati           | esatta (bit-identica alla mesh) |
//! | `Transform`    | trasforma gli 8 angoli del bbox figlio   | esatta solo per rotazioni di 90°, altrimenti limite superiore |
//! | `Union`/`Hull` | unione dei bbox dei figli                | esatta                          |
//! | `Difference`   | bbox della base                          | **limite superiore**: se un taglio rimuove un estremo il bbox reale è più piccolo |
//! | `Intersection` | intersezione dei bbox                    | **limite superiore**            |
//!
//! `Ok(None)` indica un solido vuoto (es. intersezione di bbox disgiunti).
//! Gli errori replicano quelli del kernel mesh (dimensioni invalide, operazioni non supportate),
//! così un'ancora non riesce dove la valutazione della mesh fallirebbe.

use crate::KernelError;
use crate::mesh::{Aabb, Vec3};
use forma_ir::{IrArena, IrHash, IrOp, NodeId};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Validazione delle primitive, condivisa tra tassellazione e bbox analitico.
pub fn validate_primitive(op: &IrOp) -> Result<(), KernelError> {
    match op {
        IrOp::Box { x, y, z, .. } if *x <= 0.0 || *y <= 0.0 || *z <= 0.0 => {
            Err(KernelError::InvalidDimensions("box dimensions must be > 0"))
        }
        IrOp::Cylinder {
            r_bottom, r_top, h, ..
        } if *h <= 0.0
            || *r_bottom < 0.0
            || *r_top < 0.0
            || (*r_bottom == 0.0 && *r_top == 0.0) =>
        {
            Err(KernelError::InvalidDimensions(
                "cylinder height and at least one radius must be > 0",
            ))
        }
        IrOp::Sphere { r, .. } if *r <= 0.0 => {
            Err(KernelError::InvalidDimensions("sphere radius must be > 0"))
        }
        IrOp::Torus {
            major_r, minor_r, ..
        } if *major_r <= 0.0 || *minor_r <= 0.0 => {
            Err(KernelError::InvalidDimensions("torus radii must be > 0"))
        }
        IrOp::Polyhedron {
            vertices,
            triangles,
        } if vertices.len() < 4
            || triangles.len() < 4
            || vertices
                .iter()
                .any(|v| !v[0].is_finite() || !v[1].is_finite() || !v[2].is_finite())
            || triangles.iter().any(|t| {
                (t[0] as usize) >= vertices.len()
                    || (t[1] as usize) >= vertices.len()
                    || (t[2] as usize) >= vertices.len()
                    || t[0] == t[1]
                    || t[1] == t[2]
                    || t[2] == t[0]
            }) =>
        {
            Err(KernelError::InvalidDimensions(
                "polyhedron requires valid manifold vertices and triangles",
            ))
        }
        _ => Ok(()),
    }
}

pub fn unsupported_name(op: &IrOp) -> Option<&'static str> {
    match op {
        IrOp::Chamfer { .. } => Some("chamfer"),
        IrOp::Refine { .. } => Some("refine"),
        IrOp::Smooth { .. } => Some("smooth"),
        IrOp::Simplify { .. } => Some("simplify"),
        IrOp::FSphere { .. }
        | IrOp::FPrim { .. }
        | IrOp::FNoise { .. }
        | IrOp::FRepeat { .. }
        | IrOp::FMirror { .. }
        | IrOp::FClip { .. }
        | IrOp::FInflate { .. }
        | IrOp::FCrease { .. }
        | IrOp::FCurveDeform { .. }
        | IrOp::FVarOffset { .. }
        | IrOp::FPanelCut { .. }
        | IrOp::FEmboss { .. }
        | IrOp::FStamp { .. }
        | IrOp::FWarp { .. }
        | IrOp::FLatticeGrad { .. }
        | IrOp::FTranslate { .. }
        | IrOp::FPaint { .. }
        | IrOp::FPaintWhere { .. }
        | IrOp::FPaintDecal { .. }
        | IrOp::FPaintGradient { .. }
        | IrOp::FPaintByNormal { .. }
        | IrOp::FPaintCurvature { .. }
        | IrOp::FPaintTexture { .. }
        | IrOp::FRotate { .. }
        | IrOp::FScale { .. }
        | IrOp::FSmoothUnion { .. }
        | IrOp::FFromSolid { .. }
        | IrOp::FOffset { .. }
        | IrOp::FShell { .. }
        | IrOp::FLattice { .. }
        | IrOp::FDisplace { .. }
        | IrOp::FEdges { .. }
        | IrOp::FChamfer { .. }
        | IrOp::FFaces { .. }
        | IrOp::FBool { .. }
        | IrOp::FSmoothBool { .. } => Some("field"),
        _ => None,
    }
}

pub fn unsupported_error(op: &IrOp) -> KernelError {
    match op {
        IrOp::Shape2(_) => KernelError::NotSolid("shape2"),
        IrOp::Union2(_) => KernelError::NotSolid("union2"),
        IrOp::Intersection2(_) => KernelError::NotSolid("intersection2"),
        IrOp::Difference2 { .. } => KernelError::NotSolid("difference2"),
        IrOp::Offset2 { .. } => KernelError::NotSolid("offset2"),
        IrOp::Transform2 { .. } => KernelError::NotSolid("transform2"),
        IrOp::Path { .. } => KernelError::NotSolid("path"),
        _ => KernelError::UnsupportedOp(unsupported_name(op).unwrap_or("unknown")),
    }
}

struct Acc {
    min: Vec3,
    max: Vec3,
}

impl Acc {
    fn new(p: Vec3) -> Self {
        Self { min: p, max: p }
    }
    fn push(&mut self, p: Vec3) {
        self.min = Vec3::new(
            self.min.x.min(p.x),
            self.min.y.min(p.y),
            self.min.z.min(p.z),
        );
        self.max = Vec3::new(
            self.max.x.max(p.x),
            self.max.y.max(p.y),
            self.max.z.max(p.z),
        );
    }
    fn finish(self) -> Aabb {
        Aabb {
            min: self.min,
            max: self.max,
        }
    }
}

fn box_bounds(x: f64, y: f64, z: f64, center: bool) -> Aabb {
    let r = |d: f64| {
        if center {
            (-d * 0.5, d * 0.5)
        } else {
            (0.0, d)
        }
    };
    let (x0, x1) = r(x);
    let (y0, y1) = r(y);
    let (z0, z1) = r(z);
    Aabb {
        min: Vec3::new(x0, y0, z0),
        max: Vec3::new(x1, y1, z1),
    }
}

/// Stessi seni/coseni della tassellazione -> estremi bit-identici ai vertici reali.
fn cylinder_bounds(rb: f64, rt: f64, h: f64, segments: u32, center: bool) -> Aabb {
    let segs = segments.max(3);
    let (z0, z1) = if center {
        (-h * 0.5, h * 0.5)
    } else {
        (0.0, h)
    };
    let mut acc = Acc::new(Vec3::new(0.0, 0.0, z0));
    acc.push(Vec3::new(0.0, 0.0, z1));
    for i in 0..segs {
        let (s, c) = (TAU * (i as f64) / (segs as f64)).sin_cos();
        acc.push(Vec3::new(rb * c, rb * s, z0));
        acc.push(Vec3::new(rt * c, rt * s, z1));
    }
    acc.finish()
}

fn sphere_bounds(r: f64, segments: u32) -> Aabb {
    let slices = segments.max(6);
    let stacks = (slices / 2).max(3);
    let mut acc = Acc::new(Vec3::new(0.0, 0.0, r));
    acc.push(Vec3::new(0.0, 0.0, -r));
    for st in 1..stacks {
        let (sin_p, cos_p) = (PI * (st as f64) / (stacks as f64)).sin_cos();
        for sl in 0..slices {
            let (sin_t, cos_t) = (TAU * (sl as f64) / (slices as f64)).sin_cos();
            acc.push(Vec3::new(r * sin_p * cos_t, r * sin_p * sin_t, r * cos_p));
        }
    }
    acc.finish()
}

fn torus_bounds(major_r: f64, minor_r: f64, maj: u32, min: u32) -> Aabb {
    let maj = maj.max(6);
    let min = min.max(4);
    let mut acc: Option<Acc> = None;
    for i in 0..maj {
        let (su, cu) = (TAU * (i as f64) / (maj as f64)).sin_cos();
        for j in 0..min {
            let (sv, cv) = (TAU * (j as f64) / (min as f64)).sin_cos();
            let rad = major_r + minor_r * cv;
            let p = Vec3::new(rad * cu, rad * su, minor_r * sv);
            match acc.as_mut() {
                Some(a) => a.push(p),
                None => acc = Some(Acc::new(p)),
            }
        }
    }
    acc.expect("torus has vertices").finish()
}

fn polyhedron_bounds(vertices: &[[f64; 3]]) -> Aabb {
    let mut acc = Acc::new(Vec3::new(vertices[0][0], vertices[0][1], vertices[0][2]));
    for v in &vertices[1..] {
        acc.push(Vec3::new(v[0], v[1], v[2]));
    }
    acc.finish()
}

fn extrude_bounds(
    region: &forma_geom2::Region,
    height: f64,
    twist_rad: f64,
    scale_top: [f64; 2],
) -> Result<Option<Aabb>, KernelError> {
    if !height.is_finite()
        || height <= 0.0
        || !twist_rad.is_finite()
        || !scale_top[0].is_finite()
        || !scale_top[1].is_finite()
        || scale_top[0] < 1e-6
        || scale_top[1] < 1e-6
    {
        return Err(KernelError::InvalidDimensions(
            "extrude requires height > 0 and positive finite scale",
        ));
    }
    if region.is_empty() {
        return Err(KernelError::InvalidDimensions(
            "cannot sweep an empty 2D region",
        ));
    }
    let steps = crate::sweep::extrude_steps(twist_rad, scale_top);
    let mut acc: Option<Acc> = None;
    for layer in 0..=steps {
        let t = layer as f64 / steps as f64;
        for ring in region.rings() {
            for &pt in ring.points() {
                let p = crate::sweep::extrude_point(pt, height, twist_rad, scale_top, t);
                match acc.as_mut() {
                    Some(a) => a.push(p),
                    None => acc = Some(Acc::new(p)),
                }
            }
        }
    }
    Ok(acc.map(Acc::finish))
}

fn revolve_bounds(
    region: &forma_geom2::Region,
    angle_rad: f64,
    segments: u32,
) -> Result<Option<Aabb>, KernelError> {
    if !angle_rad.is_finite() || angle_rad <= 0.0 || angle_rad > TAU + 1e-9 {
        return Err(KernelError::InvalidDimensions(
            "revolve angle must be in (0, 2*PI]",
        ));
    }
    if region.is_empty() {
        return Err(KernelError::InvalidDimensions(
            "cannot sweep an empty 2D region",
        ));
    }
    let angle = angle_rad.min(TAU);
    let is_full_turn = (TAU - angle).abs() <= 1e-9;
    let steps = crate::sweep::revolve_steps(angle, segments);
    let n_slices = if is_full_turn { steps } else { steps + 1 };

    let mut acc: Option<Acc> = None;
    for ring in region.rings() {
        for &pt in ring.points() {
            if pt[0] < 0 {
                return Err(KernelError::InvalidDimensions(
                    "revolve profile must have x >= 0",
                ));
            }
            for s in 0..n_slices {
                let theta = if is_full_turn {
                    TAU * (s as f64) / (steps as f64)
                } else {
                    angle * (s as f64) / (steps as f64)
                };
                let p = crate::sweep::revolve_point(pt, theta);
                match acc.as_mut() {
                    Some(a) => a.push(p),
                    None => acc = Some(Acc::new(p)),
                }
            }
        }
    }
    Ok(acc.map(Acc::finish))
}

fn transform_bounds(b: &Aabb, m: &forma_ir::Mat4) -> Aabb {
    let mut acc: Option<Acc> = None;
    for i in 0..8 {
        let p = Vec3::new(
            if i & 1 == 0 { b.min.x } else { b.max.x },
            if i & 2 == 0 { b.min.y } else { b.max.y },
            if i & 4 == 0 { b.min.z } else { b.max.z },
        )
        .transform(m);
        match acc.as_mut() {
            Some(a) => a.push(p),
            None => acc = Some(Acc::new(p)),
        }
    }
    acc.expect("8 corners").finish()
}

pub fn union_aabb(a: &Aabb, b: &Aabb) -> Aabb {
    Aabb {
        min: Vec3::new(
            a.min.x.min(b.min.x),
            a.min.y.min(b.min.y),
            a.min.z.min(b.min.z),
        ),
        max: Vec3::new(
            a.max.x.max(b.max.x),
            a.max.y.max(b.max.y),
            a.max.z.max(b.max.z),
        ),
    }
}

/// Intersezione di due AABB (`None` se disgiunti; i bordi a contatto contano come sovrapposti).
pub fn intersect_aabb(a: &Aabb, b: &Aabb) -> Option<Aabb> {
    let r = Aabb {
        min: Vec3::new(
            a.min.x.max(b.min.x),
            a.min.y.max(b.min.y),
            a.min.z.max(b.min.z),
        ),
        max: Vec3::new(
            a.max.x.min(b.max.x),
            a.max.y.min(b.max.y),
            a.max.z.min(b.max.z),
        ),
    };
    (r.min.x <= r.max.x && r.min.y <= r.max.y && r.min.z <= r.max.z).then_some(r)
}

pub fn expand(b: &Aabb, pad: f64) -> Aabb {
    Aabb {
        min: Vec3::new(b.min.x - pad, b.min.y - pad, b.min.z - pad),
        max: Vec3::new(b.max.x + pad, b.max.y + pad, b.max.z + pad),
    }
}

/// Memo dei bbox per `IrHash` (stabile tra arene clonate). O(nodi) in totale.
#[derive(Debug, Default)]
pub struct BoundsMemo {
    memo: HashMap<IrHash, Option<Aabb>>,
}

impl BoundsMemo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bounds(&mut self, arena: &IrArena, id: NodeId) -> Result<Option<Aabb>, KernelError> {
        let node = arena.get(id);
        if let Some(&b) = self.memo.get(&node.hash) {
            return Ok(b);
        }
        let b = match &node.op {
            op @ (IrOp::Box { .. }
            | IrOp::Cylinder { .. }
            | IrOp::Sphere { .. }
            | IrOp::Torus { .. }
            | IrOp::Polyhedron { .. }) => {
                validate_primitive(op)?;
                Some(match op {
                    IrOp::Box { x, y, z, center } => box_bounds(*x, *y, *z, *center),
                    IrOp::Cylinder {
                        r_bottom,
                        r_top,
                        h,
                        segments,
                        center,
                    } => cylinder_bounds(*r_bottom, *r_top, *h, *segments, *center),
                    IrOp::Sphere { r, segments } => sphere_bounds(*r, *segments),
                    IrOp::Torus {
                        major_r,
                        minor_r,
                        major_segments,
                        minor_segments,
                    } => torus_bounds(*major_r, *minor_r, *major_segments, *minor_segments),
                    IrOp::Polyhedron { vertices, .. } => polyhedron_bounds(vertices),
                    _ => unreachable!(),
                })
            }
            IrOp::Extrude {
                profile,
                height,
                twist_rad,
                scale_top,
            } => {
                let region = crate::region::realize_region(arena, *profile)?;
                extrude_bounds(&region, *height, *twist_rad, *scale_top)?
            }
            IrOp::Revolve {
                profile,
                angle_rad,
                segments,
            } => {
                let region = crate::region::realize_region(arena, *profile)?;
                revolve_bounds(&region, *angle_rad, *segments)?
            }
            IrOp::Transform { child, matrix } => self
                .bounds(arena, *child)?
                .map(|b| transform_bounds(&b, matrix)),
            IrOp::Union(children) | IrOp::Hull(children) => {
                let mut out: Option<Aabb> = None;
                for &c in children {
                    if let Some(b) = self.bounds(arena, c)? {
                        out = Some(match out {
                            Some(o) => union_aabb(&o, &b),
                            None => b,
                        });
                    }
                }
                out
            }
            IrOp::Difference { base, subtract } => {
                // Valida anche i tagli (parità di errori col kernel), ma il bbox è quello della base.
                for &s in subtract {
                    self.bounds(arena, s)?;
                }
                self.bounds(arena, *base)?
            }
            IrOp::Intersection(children) => {
                let mut out: Option<Option<Aabb>> = None;
                for &c in children {
                    let b = self.bounds(arena, c)?;
                    out = Some(match (out, b) {
                        (None, b) => b,
                        (Some(Some(o)), Some(b)) => intersect_aabb(&o, &b),
                        _ => None,
                    });
                }
                out.unwrap_or(None)
            }
            IrOp::Sweep {
                profile,
                path,
                twist_rad,
                scale_end,
            } => {
                let m =
                    crate::sweep::sweep_from_ir(arena, *profile, *path, *twist_rad, *scale_end)?;
                Some(m.aabb())
            }
            IrOp::Loft {
                sections,
                zs,
                samples,
                smooth,
                steps,
            } => {
                let m = crate::loft::loft_from_ir(arena, sections, zs, *samples, *smooth, *steps)?;
                Some(m.aabb())
            }
            IrOp::SweepGuide {
                profile,
                path,
                guide,
                twist_rad,
                scale_end,
            } => {
                let m = crate::sweep::sweep_from_ir_guided(
                    arena, *profile, *path, *guide, *twist_rad, *scale_end,
                )?;
                Some(m.aabb())
            }
            IrOp::LoftGuide {
                sections,
                zs,
                guide,
                samples,
                smooth,
                steps,
            } => {
                let m = crate::loft::loft_from_ir_guided(
                    arena, sections, zs, *guide, *samples, *smooth, *steps,
                )?;
                Some(m.aabb())
            }
            IrOp::Patch {
                kind,
                curves,
                grid,
                rows,
                cols,
                thickness,
                u_steps,
                v_steps,
            } => {
                let m = crate::patch::patch_from_ir(
                    arena,
                    *kind,
                    curves,
                    grid,
                    *rows,
                    *cols,
                    *thickness,
                    *u_steps,
                    *v_steps,
                )?;
                Some(m.aabb())
            }
            IrOp::Thread {
                d,
                depth,
                length,
                internal,
                ..
            } => {
                let r = *d * 0.5 + if *internal { *depth } else { 0.0 };
                Some(Aabb {
                    min: Vec3::new(-r, -r, 0.0),
                    max: Vec3::new(r, r, *length),
                })
            }
            IrOp::Heightmap {
                width,
                height,
                depth,
                base,
                ..
            } => Some(Aabb {
                min: Vec3::new(-0.5 * *width, -0.5 * *height, 0.0),
                max: Vec3::new(0.5 * *width, 0.5 * *height, *base + *depth),
            }),
            IrOp::Paint { child, .. }
            | IrOp::PaintDecal { child, .. }
            | IrOp::PaintWhere { child, .. }
            | IrOp::PaintGradient { child, .. }
            | IrOp::PaintByNormal { child, .. }
            | IrOp::PaintCurvature { child, .. }
            | IrOp::PaintTexture { child, .. }
            | IrOp::Refine { child, .. }
            | IrOp::Smooth { child, .. }
            | IrOp::Simplify { child, .. } => self.bounds(arena, *child)?,
            IrOp::FToSolid { .. } => Some(crate::field::solid_bounds(arena, id)?),
            other => {
                return Err(unsupported_error(other));
            }
        };
        self.memo.insert(node.hash, b);
        Ok(b)
    }
}

/// Bbox analitico di `root` senza mesh. Per molti nodi, riusa un [`BoundsMemo`].
pub fn analytic_bounds(arena: &IrArena, root: NodeId) -> Result<Option<Aabb>, KernelError> {
    BoundsMemo::new().bounds(arena, root)
}
