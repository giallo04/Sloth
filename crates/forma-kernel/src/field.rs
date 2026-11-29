//! Campo SDF + marching tetrahedra deterministico (nato come spike M-30a).
//!
//! `IrOp::FToSolid` valuta il sottografo di campo `F*` e ne estrae la superficie `campo = 0`.
//! Solo operazioni IEEE esatte (+, -, *, /, sqrt, abs, min, max): nessuna funzione trascendente.

use crate::{Aabb, KernelError, Mesh, Vec3};
use forma_ir::{IrArena, IrOp, NodeId};
use forma_spatial::Bvh;
use std::collections::HashMap;
use std::sync::Arc;

/// Albero SDF minimo per lo spike.
#[derive(Debug, Clone)]
pub enum Sdf {
    Sphere {
        r: f64,
    },
    Translate {
        child: Box<Sdf>,
        by: [f64; 3],
    },
    /// Campo ruotato (M-51): `inv` e' la trasposta (= inversa) della matrice di rotazione.
    Rotate {
        child: Box<Sdf>,
        inv: [[f64; 3]; 3],
    },
    /// Campo scalato (M-51): `f` fattori per asse, `k` = min dei fattori (la distanza e' esatta
    /// solo per scala uniforme, altrimenti vale per segno e meshing).
    Scale {
        child: Box<Sdf>,
        f: [f64; 3],
        k: f64,
    },
    SmoothUnion {
        a: Box<Sdf>,
        b: Box<Sdf>,
        k: f64,
    },
    /// Distanza con segno di una mesh chiusa (BVH di forma-spatial).
    Mesh(Arc<Bvh>),
    Offset {
        child: Box<Sdf>,
        delta: f64,
    },
    Shell {
        child: Box<Sdf>,
        thickness: f64,
    },
    Lattice {
        child: Box<Sdf>,
        cell: f64,
        thickness: f64,
        kind: u8,
    },
    Displace {
        child: Box<Sdf>,
        amp: f64,
        scale: f64,
        seed: u64,
    },
    /// Booleana liscia (M-48b): `op` 0 intersezione, 1 differenza.
    SmoothBool {
        a: Box<Sdf>,
        b: Box<Sdf>,
        k: f64,
        op: u8,
    },
    /// Rumore (M-48d), vedi `IrOp::FNoise`.
    Noise {
        kind: u8,
        scale: f64,
        seed: u64,
        a: f64,
        b: f64,
    },
    /// Primitiva (M-48a), vedi `IrOp::FPrim`.
    Prim {
        kind: u8,
        axis: u8,
        k: [f64; 7],
    },
    /// Capsule di raggio `radius` attorno a segmenti di spigolo (M-44).
    Edges {
        segs: Arc<Vec<EdgeSeg>>,
        radius: f64,
    },
    /// Triangoli selezionati di un solido, dilatati di `radius` (M-44c).
    Faces {
        tris: Arc<Vec<[[f64; 3]; 3]>>,
        radius: f64,
    },
    /// Cuneo di smusso di lato `c` sugli spigoli convessi (M-44).
    Chamfer {
        segs: Arc<Vec<EdgeSeg>>,
        c: f64,
    },
    /// Ripetizione finita (M-48e), vedi `IrOp::FRepeat`.
    Repeat {
        child: Box<Sdf>,
        axis: u8,
        period: f64,
        count: u32,
    },
    /// Deformazione di coordinate (M-32), vedi `IrOp::FWarp`.
    Warp {
        child: Box<Sdf>,
        kind: u8,
        axis: u8,
        axis2: u8,
        k: f64,
        c: f64,
    },
    /// Specchio (M-48e), vedi `IrOp::FMirror`.
    Mirror {
        child: Box<Sdf>,
        axis: u8,
        offset: f64,
    },
    /// Reticolo graduato (M-48e), vedi `IrOp::FLatticeGrad`.
    LatticeGrad {
        child: Box<Sdf>,
        cell: f64,
        t0: f64,
        t1: f64,
        axis: u8,
        z0: f64,
        z1: f64,
        kind: u8,
    },
    /// 0 intersezione, 1 sottrazione, 2 unione.
    Bool {
        a: Box<Sdf>,
        b: Box<Sdf>,
        op: u8,
    },
}

impl Sdf {
    pub fn eval(&self, p: [f64; 3]) -> f64 {
        match self {
            Sdf::Sphere { r } => (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() - r,
            Sdf::Translate { child, by } => child.eval([p[0] - by[0], p[1] - by[1], p[2] - by[2]]),
            Sdf::Rotate { child, inv } => child.eval([
                inv[0][0] * p[0] + inv[0][1] * p[1] + inv[0][2] * p[2],
                inv[1][0] * p[0] + inv[1][1] * p[1] + inv[1][2] * p[2],
                inv[2][0] * p[0] + inv[2][1] * p[1] + inv[2][2] * p[2],
            ]),
            Sdf::Scale { child, f, k } => child.eval([p[0] / f[0], p[1] / f[1], p[2] / f[2]]) * k,
            Sdf::SmoothUnion { a, b, k } => {
                let da = a.eval(p);
                let db = b.eval(p);
                let h = (k - (da - db).abs()).max(0.0) / k;
                da.min(db) - h * h * k * 0.25
            }
            Sdf::Prim { kind, axis, k } => prim_eval(*kind, *axis, k, p),
            Sdf::Noise {
                kind,
                scale,
                seed,
                a,
                b,
            } => {
                let q = [p[0] / scale, p[1] / scale, p[2] / scale];
                if *kind == 0 {
                    a * value_noise(*seed, q) - b
                } else {
                    scale * worley_f1(*seed, q) - a
                }
            }
            Sdf::SmoothBool { a, b, k, op } => {
                let da = a.eval(p);
                let db = if *op == 0 { b.eval(p) } else { -b.eval(p) };
                let h = (k - (da - db).abs()).max(0.0) / k;
                da.max(db) + h * h * k * 0.25
            }
            Sdf::Mesh(bvh) => bvh.signed_distance(p),
            Sdf::Offset { child, delta } => child.eval(p) - delta,
            Sdf::Shell { child, thickness } => {
                let d = child.eval(p);
                d.max(-(d + thickness))
            }
            Sdf::Lattice {
                child,
                cell,
                thickness,
                kind,
            } => child.eval(p).max(tpms_sheet(*kind, p, *cell, *thickness)),
            Sdf::Displace {
                child,
                amp,
                scale,
                seed,
            } => {
                let q = [p[0] / scale, p[1] / scale, p[2] / scale];
                child.eval(p) - amp * value_noise(*seed, q)
            }
            Sdf::Edges { segs, radius } => {
                let mut best = f64::MAX;
                for s in segs.iter() {
                    let d = seg_dist(p, s.a, s.b);
                    if d < best {
                        best = d;
                    }
                }
                if best == f64::MAX {
                    1.0e30
                } else {
                    best - radius
                }
            }
            Sdf::Faces { tris, radius } => {
                let mut best = f64::MAX;
                for t in tris.iter() {
                    let d = tri_dist(p, t[0], t[1], t[2]);
                    if d < best {
                        best = d;
                    }
                }
                if best == f64::MAX {
                    1.0e30
                } else {
                    best - radius
                }
            }
            Sdf::Chamfer { segs, c } => {
                let mut best = 1.0e30_f64;
                for s in segs.iter() {
                    if !s.convex {
                        continue;
                    }
                    let sum = [s.n1[0] + s.n2[0], s.n1[1] + s.n2[1], s.n1[2] + s.n2[2]];
                    let sl = dot3(sum, sum).sqrt();
                    if sl < 1.0e-9 {
                        continue;
                    }
                    let k = dot3(s.n1, s.n2);
                    let thr = c * (1.0 - k * k).max(0.0).sqrt() / sl;
                    let m = [sum[0] / sl, sum[1] / sl, sum[2] / sl];
                    let ap = [p[0] - s.a[0], p[1] - s.a[1], p[2] - s.a[2]];
                    let dplane = dot3(m, ap) + thr;
                    let w = (-dplane).max(seg_dist(p, s.a, s.b) - 2.0 * c);
                    if w < best {
                        best = w;
                    }
                }
                best
            }
            Sdf::Repeat {
                child,
                axis,
                period,
                count,
            } => {
                let a = *axis as usize;
                let s = (p[a] / period).round().clamp(0.0, (*count - 1) as f64);
                let mut q = p;
                q[a] = p[a] - period * s;
                child.eval(q)
            }
            Sdf::Mirror {
                child,
                axis,
                offset,
            } => {
                let a = *axis as usize;
                let mut q = p;
                q[a] = offset + (p[a] - offset).abs();
                child.eval(q)
            }
            Sdf::Warp {
                child,
                kind,
                axis,
                axis2,
                k,
                c,
            } => warp_eval(child, *kind, *axis, *axis2, *k, *c, p),
            Sdf::LatticeGrad {
                child,
                cell,
                t0,
                t1,
                axis,
                z0,
                z1,
                kind,
            } => {
                let u = ((p[*axis as usize] - z0) / (z1 - z0)).clamp(0.0, 1.0);
                let t = t0 + (t1 - t0) * u;
                child.eval(p).max(tpms_sheet(*kind, p, *cell, t))
            }
            Sdf::Bool { a, b, op } => {
                let da = a.eval(p);
                let db = b.eval(p);
                match *op {
                    0 => da.max(db),
                    1 => da.max(-db),
                    _ => da.min(db),
                }
            }
        }
    }
}

/// SDF delle primitive (M-48a), solo operazioni IEEE esatte. Cilindro e toro hanno
/// l'asse `axis`; (u, v, w) sono le coordinate con `w` lungo l'asse.
fn prim_eval(kind: u8, axis: u8, k: &[f64; 7], p: [f64; 3]) -> f64 {
    let a = axis as usize;
    let (u, v, w) = (p[(a + 1) % 3], p[(a + 2) % 3], p[a]);
    match kind {
        0 => {
            let r = k[3];
            let q: [f64; 3] = std::array::from_fn(|i| p[i].abs() - (k[i] * 0.5 - r));
            let outside =
                (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2) + q[2].max(0.0).powi(2)).sqrt();
            outside + q[0].max(q[1]).max(q[2]).min(0.0) - r
        }
        1 => {
            let dx = (u * u + v * v).sqrt() - k[0];
            let dy = w.abs() - k[1] * 0.5;
            dx.max(dy).min(0.0) + (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt()
        }
        2 => {
            let q = (u * u + v * v).sqrt() - k[0];
            (q * q + w * w).sqrt() - k[1]
        }
        3 => seg_dist(p, [k[0], k[1], k[2]], [k[3], k[4], k[5]]) - k[6],
        _ => k[0] * p[0] + k[1] * p[1] + k[2] * p[2] - k[3],
    }
}

/// Estensione di una primitiva; il piano e' illimitato.
fn prim_extent(kind: u8, axis: u8, k: &[f64; 7]) -> Result<([f64; 3], [f64; 3]), KernelError> {
    let a = axis as usize;
    let (iu, iv, iw) = ((a + 1) % 3, (a + 2) % 3, a);
    let neg = |h: [f64; 3]| h.map(|x| -x);
    match kind {
        0 => {
            let hi: [f64; 3] = std::array::from_fn(|i| k[i] * 0.5);
            Ok((neg(hi), hi))
        }
        1 | 2 => {
            let (rad, half) = if kind == 1 {
                (k[0], k[1] * 0.5)
            } else {
                (k[0] + k[1], k[1])
            };
            let mut hi = [0.0_f64; 3];
            hi[iu] = rad;
            hi[iv] = rad;
            hi[iw] = half;
            Ok((neg(hi), hi))
        }
        3 => Ok((
            std::array::from_fn(|i| k[i].min(k[i + 3]) - k[6]),
            std::array::from_fn(|i| k[i].max(k[i + 3]) + k[6]),
        )),
        _ => Err(KernelError::InvalidDimensions(
            "field_plane is unbounded: intersect it with a bounded field before field_to_solid",
        )),
    }
}

fn is_unbounded(arena: &IrArena, id: NodeId) -> bool {
    matches!(
        arena.get(id).op,
        IrOp::FPrim { kind: 4, .. } | IrOp::FNoise { .. }
    )
}

/// Valuta un campo deformato (M-32). twist: rotazione attorno a `axis` di `k * t` rad; taper:
/// scala trasversale `1 + k * t`; bend: arco di curvatura `|k|` nel piano (`axis`, `axis2`);
/// draft: offset lineare `k * (t - c)`. Solo operazioni IEEE esatte e `libm`.
fn warp_eval(child: &Sdf, kind: u8, axis: u8, axis2: u8, k: f64, c: f64, p: [f64; 3]) -> f64 {
    let a = axis as usize;
    let t1 = (a + 1) % 3;
    let t2 = (a + 2) % 3;
    match kind {
        0 => {
            let th = k * p[a];
            let (s, co) = (libm::sin(th), libm::cos(th));
            let mut q = p;
            q[t1] = p[t1] * co + p[t2] * s;
            q[t2] = -p[t1] * s + p[t2] * co;
            child.eval(q)
        }
        1 => {
            let f = 1.0 + k * p[a];
            if f <= 1.0e-6 {
                return 1.0e6;
            }
            let mut q = p;
            q[t1] = p[t1] / f;
            q[t2] = p[t2] / f;
            child.eval(q) * f
        }
        2 => {
            let b = axis2 as usize;
            let kk = k.abs();
            let sg = if k < 0.0 { -1.0 } else { 1.0 };
            let radius = 1.0 / kk;
            let dx = p[a];
            let dy = radius - sg * p[b];
            let r = (dx * dx + dy * dy).sqrt();
            let th = libm::atan2(dx, dy);
            let mut q = p;
            q[a] = th / kk;
            q[b] = sg * (radius - r);
            child.eval(q)
        }
        4 => {
            let b = axis2 as usize;
            let mut q = p;
            q[b] = p[b] - k * p[a];
            child.eval(q)
        }
        5 => {
            let b = axis2 as usize;
            let mut q = p;
            q[b] = p[b] - k * libm::sin(std::f64::consts::TAU * p[a] / c);
            child.eval(q)
        }
        _ => child.eval(p) - k * (p[a] - c),
    }
}

/// Bound conservativo di un campo deformato (M-32).
fn warp_extent(
    kind: u8,
    axis: u8,
    axis2: u8,
    k: f64,
    c: f64,
    lo: [f64; 3],
    hi: [f64; 3],
) -> Result<([f64; 3], [f64; 3]), KernelError> {
    let a = axis as usize;
    let t1 = (a + 1) % 3;
    let t2 = (a + 2) % 3;
    let (mut nlo, mut nhi) = (lo, hi);
    match kind {
        0 => {
            let m1 = lo[t1].abs().max(hi[t1].abs());
            let m2 = lo[t2].abs().max(hi[t2].abs());
            let rho = (m1 * m1 + m2 * m2).sqrt();
            for i in [t1, t2] {
                nlo[i] = -rho;
                nhi[i] = rho;
            }
        }
        1 => {
            let f0 = (1.0 + k * lo[a]).max(0.0);
            let f1 = (1.0 + k * hi[a]).max(0.0);
            if f0 == 0.0 && f1 == 0.0 {
                return Err(KernelError::InvalidDimensions(
                    "taper collapses the whole field: scale reaches zero before the part",
                ));
            }
            for i in [t1, t2] {
                let cs = [lo[i] * f0, lo[i] * f1, hi[i] * f0, hi[i] * f1];
                nlo[i] = cs.iter().copied().fold(f64::INFINITY, f64::min);
                nhi[i] = cs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            }
        }
        2 => {
            let b = axis2 as usize;
            if b == a || b > 2 {
                return Err(KernelError::InvalidDimensions(
                    "bend: `toward` must differ from `axis`",
                ));
            }
            let kk = k.abs();
            let sg = if k < 0.0 { -1.0 } else { 1.0 };
            let radius = 1.0 / kk;
            let (v0, v1) = (sg * lo[b], sg * hi[b]);
            let (vmin, vmax) = (v0.min(v1), v0.max(v1));
            if vmax >= radius {
                return Err(KernelError::InvalidDimensions(
                    "bend: the part reaches the centre of curvature, increase `over` or reduce `angle`",
                ));
            }
            let (rmin, rmax) = (radius - vmax, radius - vmin);
            let (th0, th1) = (kk * lo[a], kk * hi[a]);
            let half = std::f64::consts::FRAC_PI_2;
            let n0 = (th0 / half).ceil() as i64;
            let n1 = ((th1 / half).floor() as i64).min(n0 + 3);
            let mut angles = vec![th0, th1];
            for n in n0..=n1 {
                angles.push(n as f64 * half);
            }
            let (mut tl, mut th_, mut ul, mut uh) = (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            );
            for &ang in &angles {
                for &r in &[rmin, rmax] {
                    let t = r * libm::sin(ang);
                    let u = sg * (radius - r * libm::cos(ang));
                    tl = tl.min(t);
                    th_ = th_.max(t);
                    ul = ul.min(u);
                    uh = uh.max(u);
                }
            }
            nlo[a] = tl;
            nhi[a] = th_;
            nlo[b] = ul;
            nhi[b] = uh;
        }
        3 => {
            let g = k.abs() * (lo[a] - c).abs().max((hi[a] - c).abs());
            nlo = std::array::from_fn(|i| lo[i] - g);
            nhi = std::array::from_fn(|i| hi[i] + g);
        }
        4 | 5 => {
            let b = axis2 as usize;
            if b == a || b > 2 {
                return Err(KernelError::InvalidDimensions(
                    "shear/wave: `along` must differ from `axis`",
                ));
            }
            if kind == 4 {
                let (m0, m1) = (k * lo[a], k * hi[a]);
                nlo[b] = lo[b] + m0.min(m1);
                nhi[b] = hi[b] + m0.max(m1);
            } else {
                let amp = k.abs();
                nlo[b] = lo[b] - amp;
                nhi[b] = hi[b] + amp;
            }
        }
        _ => {
            return Err(KernelError::InvalidDimensions("unknown warp kind"));
        }
    }
    Ok((nlo, nhi))
}
/// Segmento di spigolo vivo con le normali delle due facce adiacenti (M-44).
#[derive(Debug, Clone)]
pub struct EdgeSeg {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub n1: [f64; 3],
    pub n2: [f64; 3],
    pub convex: bool,
}

/// Massimo di segmenti selezionabili (la valutazione e' lineare nei segmenti).
const MAX_EDGE_SEGS: usize = 20_000;

/// Massimo di triangoli selezionabili da `faces` (valutazione lineare nei triangoli).
const MAX_FACE_TRIS: usize = 20_000;

/// Come `collect_edges_pos`, tenendo solo gli spigoli con entrambi gli estremi dentro il box
/// `[xmin, ymin, zmin, xmax, ymax, zmax]` (tolleranza 1e-6 mm). M-44c.
pub fn collect_edges_within(
    mesh: &Mesh,
    cos_angle: f64,
    dir: u8,
    kind: u8,
    pos: Option<(u8, f64, f64)>,
    within: Option<[f64; 6]>,
) -> Vec<EdgeSeg> {
    let segs = collect_edges_pos(mesh, cos_angle, dir, kind, pos);
    match within {
        None => segs,
        Some(w) => {
            let t = 1.0e-6;
            let inside = |p: [f64; 3]| (0..3).all(|i| p[i] >= w[i] - t && p[i] <= w[3 + i] + t);
            segs.into_iter()
                .filter(|s| inside(s.a) && inside(s.b))
                .collect()
        }
    }
}

/// Triangoli con normale entro l'angolo (coseno `cos_angle`) da `dir` (0..2 = +x,+y,+z,
/// 3..5 = -x,-y,-z). M-44c.
pub fn collect_face_tris(mesh: &Mesh, cos_angle: f64, dir: u8) -> Vec<[[f64; 3]; 3]> {
    let mut d = [0.0_f64; 3];
    d[(dir % 3) as usize] = if dir < 3 { 1.0 } else { -1.0 };
    let mut out = Vec::new();
    for t in &mesh.triangles {
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        let n = b.sub(a).cross(c.sub(a));
        let len = n.length();
        if len < 1.0e-12 {
            continue;
        }
        let nn = [n.x / len, n.y / len, n.z / len];
        if dot3(nn, d) >= cos_angle {
            out.push([[a.x, a.y, a.z], [b.x, b.y, b.z], [c.x, c.y, c.z]]);
        }
    }
    out
}

/// Distanza fra un punto e un triangolo (punto piu' vicino, Ericson). Solo operazioni IEEE.
fn tri_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let sub = |u: [f64; 3], v: [f64; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    let lin = |o: [f64; 3], u: [f64; 3], s: f64, v: [f64; 3], t: f64| {
        [
            o[0] + u[0] * s + v[0] * t,
            o[1] + u[1] * s + v[1] * t,
            o[2] + u[2] * s + v[2] * t,
        ]
    };
    let cp = |q: [f64; 3]| {
        let e = sub(p, q);
        dot3(e, e).sqrt()
    };
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot3(ab, ap);
    let d2 = dot3(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return cp(a);
    }
    let bp = sub(p, b);
    let d3 = dot3(ab, bp);
    let d4 = dot3(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return cp(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return cp(lin(a, ab, v, ab, 0.0));
    }
    let cv = sub(p, c);
    let d5 = dot3(ab, cv);
    let d6 = dot3(ac, cv);
    if d6 >= 0.0 && d5 <= d6 {
        return cp(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return cp(lin(a, ac, w, ac, 0.0));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        return cp(lin(b, bc, w, bc, 0.0));
    }
    let denom = 1.0 / (va + vb + vc);
    cp(lin(a, ab, vb * denom, ac, vc * denom))
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn seg_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let l2 = dot3(ab, ab);
    let t = if l2 > 0.0 {
        (dot3(ap, ab) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [ap[0] - t * ab[0], ap[1] - t * ab[1], ap[2] - t * ab[2]];
    dot3(q, q).sqrt()
}

/// Spigoli con angolo fra le normali >= angolo (coseno <= `cos_angle`), in ordine deterministico.
/// `dir`: 0 qualsiasi, 1..3 = quasi paralleli a x, y, z. `kind`: 0 qualsiasi, 1 convessi, 2 concavi.
pub fn collect_edges(mesh: &Mesh, cos_angle: f64, dir: u8, kind: u8) -> Vec<EdgeSeg> {
    collect_edges_pos(mesh, cos_angle, dir, kind, None)
}

/// Come `collect_edges`, con filtro di posizione `(asse, min, max)` (M-44b): tiene solo gli
/// spigoli i cui due estremi stanno lungo l'asse dentro `[min, max]` (tolleranza 1e-6 mm).
pub fn collect_edges_pos(
    mesh: &Mesh,
    cos_angle: f64,
    dir: u8,
    kind: u8,
    pos: Option<(u8, f64, f64)>,
) -> Vec<EdgeSeg> {
    use std::collections::BTreeMap;
    let q = |v: Vec3| -> [i64; 3] {
        [
            (v.x * 1.0e6).round() as i64,
            (v.y * 1.0e6).round() as i64,
            (v.z * 1.0e6).round() as i64,
        ]
    };
    type Key = ([i64; 3], [i64; 3]);
    let mut map: BTreeMap<Key, Vec<(usize, usize, usize, usize)>> = BTreeMap::new();
    for (ti, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let ia = t[k] as usize;
            let ib = t[(k + 1) % 3] as usize;
            let io = t[(k + 2) % 3] as usize;
            let (qa, qb) = (q(mesh.vertices[ia]), q(mesh.vertices[ib]));
            if qa == qb {
                continue;
            }
            let key = if qa < qb { (qa, qb) } else { (qb, qa) };
            map.entry(key).or_default().push((ti, io, ia, ib));
        }
    }
    let normal = |ti: usize| -> Option<[f64; 3]> {
        let t = mesh.triangles[ti];
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        let n = b.sub(a).cross(c.sub(a));
        let len = n.length();
        if len < 1.0e-12 {
            None
        } else {
            Some([n.x / len, n.y / len, n.z / len])
        }
    };
    let mut out = Vec::new();
    for entries in map.values() {
        if entries.len() != 2 {
            continue;
        }
        let (Some(n1), Some(n2)) = (normal(entries[0].0), normal(entries[1].0)) else {
            continue;
        };
        if dot3(n1, n2) > cos_angle {
            continue;
        }
        let va = mesh.vertices[entries[0].2];
        let vb = mesh.vertices[entries[0].3];
        let a = [va.x, va.y, va.z];
        let b = [vb.x, vb.y, vb.z];
        let o2 = mesh.vertices[entries[1].1];
        let d = dot3(n1, [o2.x - a[0], o2.y - a[1], o2.z - a[2]]);
        let convex = d < 0.0;
        if (kind == 1 && !convex) || (kind == 2 && convex) {
            continue;
        }
        if (1..=3).contains(&dir) {
            let v = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let len = dot3(v, v).sqrt();
            if len <= 0.0 || v[(dir - 1) as usize].abs() / len < 0.99 {
                continue;
            }
        }
        if let Some((axis, lo, hi)) = pos {
            let (u, v) = (a[axis as usize], b[axis as usize]);
            if u.min(v) < lo - 1.0e-6 || u.max(v) > hi + 1.0e-6 {
                continue;
            }
        }
        out.push(EdgeSeg {
            a,
            b,
            n1,
            n2,
            convex,
        });
    }
    out
}

fn solid_box_grown(
    arena: &IrArena,
    solid: NodeId,
    g: f64,
) -> Result<([f64; 3], [f64; 3]), KernelError> {
    let b = crate::bounds::analytic_bounds(arena, solid)?.ok_or(KernelError::InvalidDimensions(
        "source solid of an edge selector is empty",
    ))?;
    Ok((
        [b.min.x - g, b.min.y - g, b.min.z - g],
        [b.max.x + g, b.max.y + g, b.max.z + g],
    ))
}

/// Mix a 64 bit (splitmix64, solo operazioni intere): niente stato, quindi deterministico.
fn mix64(z: u64) -> u64 {
    let mut z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Valore pseudo-casuale in [-1, 1) su un punto del reticolo intero.
fn lattice_value(seed: u64, i: i64, j: i64, k: i64) -> f64 {
    let h = mix64(seed ^ mix64((i as u64) ^ mix64((j as u64) ^ mix64(k as u64))));
    ((h >> 11) as f64) / ((1u64 << 53) as f64) * 2.0 - 1.0
}

/// Rumore di valore con interpolazione smoothstep, in [-1, 1].
fn value_noise(seed: u64, p: [f64; 3]) -> f64 {
    let fl = [p[0].floor(), p[1].floor(), p[2].floor()];
    let i = [fl[0] as i64, fl[1] as i64, fl[2] as i64];
    let t: [f64; 3] = std::array::from_fn(|a| {
        let x = p[a] - fl[a];
        x * x * (3.0 - 2.0 * x)
    });
    let corner = |dx: i64, dy: i64, dz: i64| {
        lattice_value(
            seed,
            i[0].wrapping_add(dx),
            i[1].wrapping_add(dy),
            i[2].wrapping_add(dz),
        )
    };
    let lerp = |a: f64, b: f64, s: f64| a + (b - a) * s;
    let x00 = lerp(corner(0, 0, 0), corner(1, 0, 0), t[0]);
    let x10 = lerp(corner(0, 1, 0), corner(1, 1, 0), t[0]);
    let x01 = lerp(corner(0, 0, 1), corner(1, 0, 1), t[0]);
    let x11 = lerp(corner(0, 1, 1), corner(1, 1, 1), t[0]);
    let y0 = lerp(x00, x10, t[1]);
    let y1 = lerp(x01, x11, t[1]);
    lerp(y0, y1, t[2])
}

/// Stima del gradiente medio del gyroide (in unita' di 2*pi/periodo): rende `thickness`
/// uno spessore di parete approssimato in mm. Non e' una distanza esatta.
const GYROID_GRAD: f64 = 1.2;

/// Lamina gyroide: negativa dentro la parete, positiva fuori. `sin`/`cos` da `libm`.
fn gyroid_sheet(p: [f64; 3], cell: f64, thickness: f64) -> f64 {
    let w = std::f64::consts::TAU / cell;
    let (x, y, z) = (p[0] * w, p[1] * w, p[2] * w);
    let g = libm::sin(x) * libm::cos(y) + libm::sin(y) * libm::cos(z) + libm::sin(z) * libm::cos(x);
    g.abs() * cell / (std::f64::consts::TAU * GYROID_GRAD) - thickness * 0.5
}

/// Mescolatore a 64 bit (splitmix64): solo operazioni intere, uguale su ogni piattaforma.
fn worley_mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Offset in [0, 1) del punto caratteristico della cella (i, j, k) lungo l'asse `ch`.
fn worley_offset(seed: u64, i: i64, j: i64, k: i64, ch: u64) -> f64 {
    let h = worley_mix(
        seed ^ worley_mix(
            i as u64
                ^ worley_mix(
                    j as u64 ^ worley_mix(k as u64 ^ ch.wrapping_mul(0x632B_E59B_D9B4_E019)),
                ),
        ),
    );
    (h >> 11) as f64 / 9_007_199_254_740_992.0
}

/// Distanza dal punto caratteristico piu' vicino (celle unitarie, 27 celle vicine).
fn worley_f1(seed: u64, p: [f64; 3]) -> f64 {
    let c = [
        p[0].floor() as i64,
        p[1].floor() as i64,
        p[2].floor() as i64,
    ];
    let mut best = f64::MAX;
    for dz in -1..=1i64 {
        for dy in -1..=1i64 {
            for dx in -1..=1i64 {
                let (i, j, k) = (
                    c[0].wrapping_add(dx),
                    c[1].wrapping_add(dy),
                    c[2].wrapping_add(dz),
                );
                let fx = i as f64 + worley_offset(seed, i, j, k, 0);
                let fy = j as f64 + worley_offset(seed, i, j, k, 1);
                let fz = k as f64 + worley_offset(seed, i, j, k, 2);
                let d2 = (p[0] - fx).powi(2) + (p[1] - fy).powi(2) + (p[2] - fz).powi(2);
                if d2 < best {
                    best = d2;
                }
            }
        }
    }
    best.sqrt()
}

/// Gradiente tipico (in coordinate scalate) della funzione TPMS sulla superficie `g = 0`,
/// per normalizzare lo spessore in mm: [gyroide (usa GYROID_GRAD), schwarz-p, diamond].
const TPMS_GRAD: [f64; 3] = [GYROID_GRAD, 1.34, 1.5];

/// Funzione implicita di Schwarz-P (kind 1) o diamond (kind 2) in coordinate scalate.
fn tpms_raw(kind: u8, x: f64, y: f64, z: f64) -> f64 {
    if kind == 1 {
        libm::cos(x) + libm::cos(y) + libm::cos(z)
    } else {
        let (sx, cx) = (libm::sin(x), libm::cos(x));
        let (sy, cy) = (libm::sin(y), libm::cos(y));
        let (sz, cz) = (libm::sin(z), libm::cos(z));
        sx * sy * sz + sx * cy * cz + cx * sy * cz + cx * cy * sz
    }
}

/// Lamina TPMS: negativa dentro la parete. Il gyroide (kind 0) resta `gyroid_sheet`.
fn tpms_sheet(kind: u8, p: [f64; 3], cell: f64, thickness: f64) -> f64 {
    if kind == 0 {
        return gyroid_sheet(p, cell, thickness);
    }
    let w = std::f64::consts::TAU / cell;
    let g = tpms_raw(kind, p[0] * w, p[1] * w, p[2] * w);
    g.abs() * cell / (std::f64::consts::TAU * TPMS_GRAD[kind as usize]) - thickness * 0.5
}

/// Griglia di campionamento. Il campo deve essere positivo sul bordo del box,
/// altrimenti la mesh risulta aperta e viene rifiutata.
#[derive(Debug, Clone, Copy)]
pub struct GridSpec {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub cell: f64,
    pub max_cells: usize,
}

/// Permutazioni degli assi della triangolazione di Kuhn (6 tetraedri per cella).
const PERMS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

struct Builder<'a> {
    vals: &'a [f64],
    min: [f64; 3],
    cell: f64,
    sx: usize,
    sy: usize,
    vertices: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    edges: HashMap<(usize, usize), u32>,
}

impl Builder<'_> {
    fn pos(&self, id: usize) -> Vec3 {
        let i = id / self.sx;
        let j = (id % self.sx) / self.sy;
        let k = id % self.sy;
        Vec3::new(
            self.min[0] + i as f64 * self.cell,
            self.min[1] + j as f64 * self.cell,
            self.min[2] + k as f64 * self.cell,
        )
    }

    fn centroid(&self, ids: &[usize]) -> Vec3 {
        let mut s = Vec3::new(0.0, 0.0, 0.0);
        for &id in ids {
            s = s.add(self.pos(id));
        }
        s.scale(1.0 / ids.len() as f64)
    }

    /// Vertice sullo spigolo di griglia (a, b): calcolato una volta, dalla coppia ordinata.
    fn edge(&mut self, a: usize, b: usize) -> u32 {
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        if let Some(&v) = self.edges.get(&(lo, hi)) {
            return v;
        }
        let va = self.vals[lo];
        let vb = self.vals[hi];
        // t lontano da 0 e 1: evita vertici quasi coincidenti (weld/degeneri a valle).
        // Distanza minima assoluta dai vertici di griglia (>= 1e-3 mm): la soglia di weld
        // di `canonicalize` e' 2e-4 mm e con celle piccole 0.001 * cell scenderebbe sotto.
        let tmin = (1.0e-3 / self.cell).clamp(0.001, 0.25);
        let t = (va / (va - vb)).clamp(tmin, 1.0 - tmin);
        let plo = self.pos(lo);
        let phi = self.pos(hi);
        let p = plo.add(phi.sub(plo).scale(t));
        let idx = self.vertices.len() as u32;
        self.vertices.push(p);
        self.edges.insert((lo, hi), idx);
        idx
    }

    /// Aggiunge un triangolo orientato in modo che la normale punti lungo `dir`
    /// (da dentro a fuori).
    fn tri(&mut self, a: u32, b: u32, c: u32, dir: Vec3) {
        let pa = self.vertices[a as usize];
        let pb = self.vertices[b as usize];
        let pc = self.vertices[c as usize];
        let n = pb.sub(pa).cross(pc.sub(pa));
        if n.dot(dir) < 0.0 {
            self.triangles.push([a, c, b]);
        } else {
            self.triangles.push([a, b, c]);
        }
    }

    fn tet(&mut self, ids: [usize; 4]) {
        let mut ins = [0usize; 4];
        let mut outs = [0usize; 4];
        let mut nin = 0;
        let mut nout = 0;
        for &id in &ids {
            if self.vals[id] < 0.0 {
                ins[nin] = id;
                nin += 1;
            } else {
                outs[nout] = id;
                nout += 1;
            }
        }
        match (nin, nout) {
            (1, 3) => {
                let e0 = self.edge(ins[0], outs[0]);
                let e1 = self.edge(ins[0], outs[1]);
                let e2 = self.edge(ins[0], outs[2]);
                let dir = self.centroid(&outs[..3]).sub(self.pos(ins[0]));
                self.tri(e0, e1, e2, dir);
            }
            (3, 1) => {
                let e0 = self.edge(ins[0], outs[0]);
                let e1 = self.edge(ins[1], outs[0]);
                let e2 = self.edge(ins[2], outs[0]);
                let dir = self.pos(outs[0]).sub(self.centroid(&ins[..3]));
                self.tri(e0, e1, e2, dir);
            }
            (2, 2) => {
                let e00 = self.edge(ins[0], outs[0]);
                let e01 = self.edge(ins[0], outs[1]);
                let e11 = self.edge(ins[1], outs[1]);
                let e10 = self.edge(ins[1], outs[0]);
                let dir = self.centroid(&outs[..2]).sub(self.centroid(&ins[..2]));
                self.tri(e00, e01, e11, dir);
                self.tri(e00, e11, e10, dir);
            }
            _ => {}
        }
    }
}

/// Limite di celle quando il chiamante non ne impone uno (`LimitsConfig::max_cells`).
pub const DEFAULT_MAX_CELLS: usize = 8_000_000;

/// Tetto fisso del kernel (memoria: ~8 byte per cella). Il limite d'utente (`max_cells`)
/// lo applica l'evaluator prima di creare il nodo; il nodo IR non lo contiene (non entra nell'hash).
pub const HARD_MAX_CELLS: usize = 64_000_000;

impl Sdf {
    /// Costruisce l'albero SDF dal sottografo IR di un campo.
    /// `solids` valuta i solidi sorgente (`FFromSolid`) con la cache del kernel chiamante.
    pub fn from_ir(
        arena: &IrArena,
        id: NodeId,
        solids: &mut dyn FnMut(NodeId) -> Result<Arc<Mesh>, KernelError>,
    ) -> Result<Sdf, KernelError> {
        match &arena.get(id).op {
            IrOp::FSphere { r } => {
                if !(r.is_finite() && *r > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "field sphere radius must be finite and > 0",
                    ));
                }
                Ok(Sdf::Sphere { r: *r })
            }
            IrOp::FTranslate { child, offset } => {
                if offset.iter().any(|o| !o.is_finite()) {
                    return Err(KernelError::InvalidDimensions(
                        "field translation must be finite",
                    ));
                }
                Ok(Sdf::Translate {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    by: *offset,
                })
            }
            IrOp::FRotate { child, angles } => {
                if angles.iter().any(|a| !a.is_finite()) {
                    return Err(KernelError::InvalidDimensions(
                        "field rotation must be finite",
                    ));
                }
                let r = rot_xyz(*angles);
                let inv = std::array::from_fn(|i| std::array::from_fn(|j| r[j][i]));
                Ok(Sdf::Rotate {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    inv,
                })
            }
            IrOp::FScale { child, factors } => {
                if factors.iter().any(|f| !(f.is_finite() && *f > 0.0)) {
                    return Err(KernelError::InvalidDimensions(
                        "field scale factors must be finite and > 0",
                    ));
                }
                Ok(Sdf::Scale {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    f: *factors,
                    k: factors[0].min(factors[1]).min(factors[2]),
                })
            }
            IrOp::FSmoothUnion { a, b, k } => {
                if !(k.is_finite() && *k > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "smooth union radius must be finite and > 0",
                    ));
                }
                Ok(Sdf::SmoothUnion {
                    a: Box::new(Sdf::from_ir(arena, *a, solids)?),
                    b: Box::new(Sdf::from_ir(arena, *b, solids)?),
                    k: *k,
                })
            }
            IrOp::FOffset { child, delta } => {
                if !delta.is_finite() {
                    return Err(KernelError::InvalidDimensions(
                        "field offset must be finite",
                    ));
                }
                Ok(Sdf::Offset {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    delta: *delta,
                })
            }
            IrOp::FShell { child, thickness } => {
                if !(thickness.is_finite() && *thickness > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "shell thickness must be finite and > 0",
                    ));
                }
                Ok(Sdf::Shell {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    thickness: *thickness,
                })
            }
            IrOp::FLattice {
                child,
                cell,
                thickness,
                kind,
            } => {
                if *kind > 2 {
                    return Err(KernelError::InvalidDimensions("unknown lattice kind"));
                }
                if !(cell.is_finite() && *cell > 0.0 && thickness.is_finite() && *thickness > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "lattice period and thickness must be finite and > 0",
                    ));
                }
                Ok(Sdf::Lattice {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    cell: *cell,
                    thickness: *thickness,
                    kind: *kind,
                })
            }
            IrOp::FDisplace {
                child,
                amp,
                scale,
                seed,
            } => {
                if !(amp.is_finite() && *amp >= 0.0 && scale.is_finite() && *scale > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "displace amplitude must be >= 0 and scale > 0",
                    ));
                }
                Ok(Sdf::Displace {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    amp: *amp,
                    scale: *scale,
                    seed: *seed as u64,
                })
            }
            IrOp::FEdges {
                solid,
                cos_angle,
                dir,
                kind,
                radius,
                pos,
                within,
                on,
            } => {
                if !(radius.is_finite() && *radius > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "edge region radius must be finite and > 0",
                    ));
                }
                let mesh = solids(*solid)?;
                let mut segs = collect_edges_within(&mesh, *cos_angle, *dir, *kind, *pos, *within);
                if let Some(o) = on {
                    let sel = Sdf::from_ir(arena, *o, solids)?;
                    segs.retain(|s| sel.eval(s.a) <= 0.0 && sel.eval(s.b) <= 0.0);
                }
                if segs.is_empty() {
                    return Err(KernelError::InvalidDimensions(
                        "no edges selected: lower `angle` or relax `dir`, `kind`, `above`, `below`, `within_min`, `within_max`, `faces`",
                    ));
                }
                if segs.len() > MAX_EDGE_SEGS {
                    return Err(KernelError::InvalidDimensions(
                        "too many selected edges: raise `angle` or filter with `dir`/`kind`",
                    ));
                }
                Ok(Sdf::Edges {
                    segs: Arc::new(segs),
                    radius: *radius,
                })
            }
            IrOp::FChamfer {
                solid,
                cos_angle,
                dir,
                c,
                pos,
                within,
                on,
            } => {
                if !(c.is_finite() && *c > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "chamfer size must be finite and > 0",
                    ));
                }
                let mesh = solids(*solid)?;
                let mut segs = collect_edges_within(&mesh, *cos_angle, *dir, 1, *pos, *within);
                if let Some(o) = on {
                    let sel = Sdf::from_ir(arena, *o, solids)?;
                    segs.retain(|s| sel.eval(s.a) <= 0.0 && sel.eval(s.b) <= 0.0);
                    if segs.is_empty() {
                        return Err(KernelError::InvalidDimensions(
                            "no edges selected: the `faces` region touches no sharp edge",
                        ));
                    }
                }
                if segs.len() > MAX_EDGE_SEGS {
                    return Err(KernelError::InvalidDimensions(
                        "too many selected edges: raise `angle` or filter with `dir`/`kind`",
                    ));
                }
                Ok(Sdf::Chamfer {
                    segs: Arc::new(segs),
                    c: *c,
                })
            }
            IrOp::FFaces {
                solid,
                cos_angle,
                dir,
                radius,
            } => {
                if !(radius.is_finite() && *radius > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "face region radius must be finite and > 0",
                    ));
                }
                let mesh = solids(*solid)?;
                let tris = collect_face_tris(&mesh, *cos_angle, *dir);
                if tris.is_empty() {
                    return Err(KernelError::InvalidDimensions(
                        "no faces selected: raise `angle` or change `dir`",
                    ));
                }
                if tris.len() > MAX_FACE_TRIS {
                    return Err(KernelError::InvalidDimensions(
                        "too many selected faces: tighten `angle` or `dir`",
                    ));
                }
                Ok(Sdf::Faces {
                    tris: Arc::new(tris),
                    radius: *radius,
                })
            }
            IrOp::FSmoothBool { a, b, k, op } => {
                if !(k.is_finite() && *k > 0.0) || *op > 1 {
                    return Err(KernelError::InvalidDimensions(
                        "smooth boolean radius must be finite and > 0",
                    ));
                }
                Ok(Sdf::SmoothBool {
                    a: Box::new(Sdf::from_ir(arena, *a, solids)?),
                    b: Box::new(Sdf::from_ir(arena, *b, solids)?),
                    k: *k,
                    op: *op,
                })
            }
            IrOp::FRepeat {
                child,
                axis,
                period,
                count,
            } => {
                if !(period.is_finite() && *period != 0.0 && *count >= 1 && *axis <= 2) {
                    return Err(KernelError::InvalidDimensions(
                        "repeat needs a finite non-zero period and a valid axis",
                    ));
                }
                Ok(Sdf::Repeat {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    axis: *axis,
                    period: *period,
                    count: *count,
                })
            }
            IrOp::FMirror {
                child,
                axis,
                offset,
            } => {
                if !(offset.is_finite() && *axis <= 2) {
                    return Err(KernelError::InvalidDimensions(
                        "mirror needs a finite offset and a valid axis",
                    ));
                }
                Ok(Sdf::Mirror {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    axis: *axis,
                    offset: *offset,
                })
            }
            IrOp::FWarp {
                child,
                kind,
                axis,
                axis2,
                k,
                c,
            } => {
                if !(*kind <= 5 && *axis <= 2 && *axis2 <= 2 && k.is_finite() && c.is_finite()) {
                    return Err(KernelError::InvalidDimensions(
                        "warp needs finite parameters and valid axes",
                    ));
                }
                Ok(Sdf::Warp {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    kind: *kind,
                    axis: *axis,
                    axis2: *axis2,
                    k: *k,
                    c: *c,
                })
            }
            IrOp::FLatticeGrad {
                child,
                cell,
                t0,
                t1,
                axis,
                z0,
                z1,
                kind,
            } => {
                if *kind > 2 || *axis > 2 {
                    return Err(KernelError::InvalidDimensions(
                        "unknown lattice kind or grade axis",
                    ));
                }
                if !(cell.is_finite()
                    && *cell > 0.0
                    && t0.is_finite()
                    && *t0 > 0.0
                    && t1.is_finite()
                    && *t1 > 0.0
                    && z0.is_finite()
                    && z1.is_finite()
                    && z0 != z1)
                {
                    return Err(KernelError::InvalidDimensions(
                        "graded lattice needs finite period, thickness > 0 and a non-empty range",
                    ));
                }
                Ok(Sdf::LatticeGrad {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    cell: *cell,
                    t0: *t0,
                    t1: *t1,
                    axis: *axis,
                    z0: *z0,
                    z1: *z1,
                    kind: *kind,
                })
            }
            IrOp::FBool { a, b, op } => Ok(Sdf::Bool {
                a: Box::new(Sdf::from_ir(arena, *a, solids)?),
                b: Box::new(Sdf::from_ir(arena, *b, solids)?),
                op: *op,
            }),
            IrOp::FPrim { kind, axis, p } => {
                if p.iter().any(|v| !v.is_finite()) || *axis > 2 {
                    return Err(KernelError::InvalidDimensions(
                        "field primitive parameters must be finite",
                    ));
                }
                Ok(Sdf::Prim {
                    kind: *kind,
                    axis: *axis,
                    k: *p,
                })
            }
            IrOp::FNoise {
                kind,
                scale,
                seed,
                a,
                b,
            } => {
                if !(scale.is_finite()
                    && *scale > 0.0
                    && a.is_finite()
                    && *a > 0.0
                    && b.is_finite())
                    || *kind > 1
                {
                    return Err(KernelError::InvalidDimensions(
                        "noise scale and amplitude must be finite and > 0",
                    ));
                }
                Ok(Sdf::Noise {
                    kind: *kind,
                    scale: *scale,
                    seed: *seed as u64,
                    a: *a,
                    b: *b,
                })
            }
            IrOp::FFromSolid { solid } => {
                let mesh = solids(*solid)?;
                let verts: Vec<[f64; 3]> = mesh.vertices.iter().map(|v| [v.x, v.y, v.z]).collect();
                let bvh =
                    Bvh::new(&verts, &mesh.triangles).map_err(KernelError::InvalidDimensions)?;
                Ok(Sdf::Mesh(Arc::new(bvh)))
            }
            _ => Err(KernelError::InvalidDimensions("node is not a field")),
        }
    }
}

/// Estensione conservativa della regione `campo < 0` (min, max).
/// L'unione liscia sporge al piu' `k/4` dall'unione dei figli.
/// Matrice di rotazione Rz*Ry*Rx (angoli in rad, come `mat4_rotation_xyz`), seno e coseno da `libm`.
fn rot_xyz(a: [f64; 3]) -> [[f64; 3]; 3] {
    let (sa, ca) = (libm::sin(a[0]), libm::cos(a[0]));
    let (sb, cb) = (libm::sin(a[1]), libm::cos(a[1]));
    let (sc, cc) = (libm::sin(a[2]), libm::cos(a[2]));
    [
        [cb * cc, sa * sb * cc - ca * sc, ca * sb * cc + sa * sc],
        [cb * sc, sa * sb * sc + ca * cc, ca * sb * sc - sa * cc],
        [-sb, sa * cb, ca * cb],
    ]
}

/// Box allineato agli assi che contiene la box `lo..hi` ruotata con `r`.
#[allow(clippy::needless_range_loop)]
fn rotated_box(lo: [f64; 3], hi: [f64; 3], r: &[[f64; 3]; 3]) -> ([f64; 3], [f64; 3]) {
    let mut nlo = [f64::INFINITY; 3];
    let mut nhi = [f64::NEG_INFINITY; 3];
    for m in 0..8usize {
        let c = [
            if m & 1 == 0 { lo[0] } else { hi[0] },
            if m & 2 == 0 { lo[1] } else { hi[1] },
            if m & 4 == 0 { lo[2] } else { hi[2] },
        ];
        for i in 0..3 {
            let v = r[i][0] * c[0] + r[i][1] * c[1] + r[i][2] * c[2];
            nlo[i] = nlo[i].min(v);
            nhi[i] = nhi[i].max(v);
        }
    }
    (nlo, nhi)
}

pub fn field_extent(arena: &IrArena, id: NodeId) -> Result<([f64; 3], [f64; 3]), KernelError> {
    match &arena.get(id).op {
        IrOp::FSphere { r } => Ok(([-*r; 3], [*r; 3])),
        IrOp::FPrim { kind, axis, p } => prim_extent(*kind, *axis, p),
        IrOp::FNoise { .. } => Err(KernelError::InvalidDimensions(
            "field_noise and field_worley are unbounded: intersect or subtract them with a bounded field before field_to_solid",
        )),
        // Lo smoothing restringe la regione: bastano i bound della booleana esatta.
        IrOp::FSmoothBool { a, b, op, .. } => {
            if *op == 0 {
                match (is_unbounded(arena, *a), is_unbounded(arena, *b)) {
                    (true, false) => return field_extent(arena, *b),
                    (false, true) => return field_extent(arena, *a),
                    _ => {}
                }
                let (la, ha) = field_extent(arena, *a)?;
                let (lb, hb) = field_extent(arena, *b)?;
                let lo: [f64; 3] = std::array::from_fn(|i| la[i].max(lb[i]));
                let hi: [f64; 3] = std::array::from_fn(|i| ha[i].min(hb[i]));
                if (0..3).any(|i| lo[i] > hi[i]) {
                    Ok((la, ha))
                } else {
                    Ok((lo, hi))
                }
            } else {
                field_extent(arena, *a)
            }
        }
        IrOp::FRotate { child, angles } => {
            let (lo, hi) = field_extent(arena, *child)?;
            Ok(rotated_box(lo, hi, &rot_xyz(*angles)))
        }
        IrOp::FScale { child, factors } => {
            let (lo, hi) = field_extent(arena, *child)?;
            Ok((
                std::array::from_fn(|i| lo[i] * factors[i]),
                std::array::from_fn(|i| hi[i] * factors[i]),
            ))
        }
        IrOp::FTranslate { child, offset } => {
            let (lo, hi) = field_extent(arena, *child)?;
            Ok((
                std::array::from_fn(|i| lo[i] + offset[i]),
                std::array::from_fn(|i| hi[i] + offset[i]),
            ))
        }
        IrOp::FSmoothUnion { a, b, k } => {
            let (la, ha) = field_extent(arena, *a)?;
            let (lb, hb) = field_extent(arena, *b)?;
            let m = *k * 0.25;
            Ok((
                std::array::from_fn(|i| la[i].min(lb[i]) - m),
                std::array::from_fn(|i| ha[i].max(hb[i]) + m),
            ))
        }
        IrOp::FOffset { child, delta } => {
            let (lo, hi) = field_extent(arena, *child)?;
            let g = delta.max(0.0);
            Ok((
                std::array::from_fn(|i| lo[i] - g),
                std::array::from_fn(|i| hi[i] + g),
            ))
        }
        IrOp::FShell { child, .. }
        | IrOp::FLattice { child, .. }
        | IrOp::FLatticeGrad { child, .. } => field_extent(arena, *child),
        IrOp::FRepeat {
            child,
            axis,
            period,
            count,
        } => {
            let (mut lo, mut hi) = field_extent(arena, *child)?;
            let a = *axis as usize;
            let span = *period * f64::from(*count - 1);
            if span >= 0.0 {
                hi[a] += span;
            } else {
                lo[a] += span;
            }
            Ok((lo, hi))
        }
        IrOp::FMirror {
            child,
            axis,
            offset,
        } => {
            let (mut lo, hi) = field_extent(arena, *child)?;
            let a = *axis as usize;
            if hi[a] < *offset {
                return Err(KernelError::InvalidDimensions(
                    "symmetric: the field lies entirely below `offset`, nothing to mirror",
                ));
            }
            lo[a] = 2.0 * *offset - hi[a];
            Ok((lo, hi))
        }
        IrOp::FWarp {
            child,
            kind,
            axis,
            axis2,
            k,
            c,
        } => {
            let (lo, hi) = field_extent(arena, *child)?;
            warp_extent(*kind, *axis, *axis2, *k, *c, lo, hi)
        }
        IrOp::FDisplace { child, amp, .. } => {
            let (lo, hi) = field_extent(arena, *child)?;
            Ok((
                std::array::from_fn(|i| lo[i] - amp),
                std::array::from_fn(|i| hi[i] + amp),
            ))
        }
        IrOp::FEdges { solid, radius, .. } => solid_box_grown(arena, *solid, *radius),
        IrOp::FChamfer { solid, c, .. } => solid_box_grown(arena, *solid, 2.0 * *c),
        IrOp::FFaces { solid, radius, .. } => solid_box_grown(arena, *solid, *radius),
        IrOp::FBool { a, b, op } => {
            if *op == 0 {
                match (is_unbounded(arena, *a), is_unbounded(arena, *b)) {
                    (true, false) => return field_extent(arena, *b),
                    (false, true) => return field_extent(arena, *a),
                    _ => {}
                }
            }
            let (la, ha) = field_extent(arena, *a)?;
            match *op {
                1 => Ok((la, ha)),
                0 => {
                    let (lb, hb) = field_extent(arena, *b)?;
                    let lo: [f64; 3] = std::array::from_fn(|i| la[i].max(lb[i]));
                    let hi: [f64; 3] = std::array::from_fn(|i| ha[i].min(hb[i]));
                    if (0..3).any(|i| lo[i] > hi[i]) {
                        Ok((la, ha))
                    } else {
                        Ok((lo, hi))
                    }
                }
                _ => {
                    let (lb, hb) = field_extent(arena, *b)?;
                    Ok((
                        std::array::from_fn(|i| la[i].min(lb[i])),
                        std::array::from_fn(|i| ha[i].max(hb[i])),
                    ))
                }
            }
        }
        IrOp::FFromSolid { solid } => {
            let b = crate::bounds::analytic_bounds(arena, *solid)?.ok_or(
                KernelError::InvalidDimensions("source solid of field_from_solid is empty"),
            )?;
            Ok(([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]))
        }
        _ => Err(KernelError::InvalidDimensions("node is not a field")),
    }
}

/// Bbox analitico (conservativo) di un nodo `FToSolid`.
pub fn solid_bounds(arena: &IrArena, id: NodeId) -> Result<Aabb, KernelError> {
    let IrOp::FToSolid { field, .. } = &arena.get(id).op else {
        return Err(KernelError::InvalidDimensions("node is not field_to_solid"));
    };
    let (lo, hi) = field_extent(arena, *field)?;
    Ok(Aabb {
        min: Vec3::new(lo[0], lo[1], lo[2]),
        max: Vec3::new(hi[0], hi[1], hi[2]),
    })
}

/// Valuta un nodo `FToSolid`: griglia allineata a multipli di `cell`, con un margine di una cella
/// (il campo deve essere positivo sul bordo).
pub fn realize_field_solid(
    arena: &IrArena,
    id: NodeId,
    max_cells: usize,
) -> Result<Mesh, KernelError> {
    realize_field_solid_counted(arena, id, max_cells).map(|(m, _)| m)
}

/// Come [`realize_field_solid`], e restituisce quante componenti sotto soglia ha scartato.
pub fn realize_field_solid_counted(
    arena: &IrArena,
    id: NodeId,
    max_cells: usize,
) -> Result<(Mesh, usize), KernelError> {
    // Chi non ha una cache propria (backend manifold) valuta i solidi sorgente col BSP.
    let mut k = crate::FallbackMeshKernel::new();
    realize_field_solid_counted_with(arena, id, max_cells, &mut |n| {
        crate::GeometryKernel::evaluate(&mut k, arena, n)
    })
}

/// Come [`realize_field_solid`], ma i solidi sorgente li valuta `solids` (cache del chiamante).
pub fn realize_field_solid_with(
    arena: &IrArena,
    id: NodeId,
    max_cells: usize,
    solids: &mut dyn FnMut(NodeId) -> Result<Arc<Mesh>, KernelError>,
) -> Result<Mesh, KernelError> {
    realize_field_solid_counted_with(arena, id, max_cells, solids).map(|(m, _)| m)
}

/// Come [`realize_field_solid_with`], e restituisce quante componenti sotto soglia ha scartato.
pub fn realize_field_solid_counted_with(
    arena: &IrArena,
    id: NodeId,
    max_cells: usize,
    solids: &mut dyn FnMut(NodeId) -> Result<Arc<Mesh>, KernelError>,
) -> Result<(Mesh, usize), KernelError> {
    let IrOp::FToSolid { field, cell } = &arena.get(id).op else {
        return Err(KernelError::InvalidDimensions("node is not field_to_solid"));
    };
    let cell = *cell;
    if !(cell.is_finite() && cell > 0.0) {
        return Err(KernelError::InvalidDimensions(
            "field cell must be finite and > 0",
        ));
    }
    let sdf = Sdf::from_ir(arena, *field, solids)?;
    let (lo, hi) = field_extent(arena, *field)?;
    let g = GridSpec {
        min: std::array::from_fn(|i| (lo[i] / cell).floor() * cell - cell),
        max: std::array::from_fn(|i| (hi[i] / cell).ceil() * cell + cell),
        cell,
        max_cells,
    };
    let mesh = field_to_mesh(&sdf, &g)?;
    // Frammenti sotto la risoluzione della griglia (volume < cell^3): non sono geometria affidabile.
    let (mesh, dropped) = drop_small_components(mesh, cell * cell * cell);
    Ok((mesh, dropped))
}

fn uf_find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// Scarta le componenti connesse con |volume| < `min_volume` (mm^3). Ritorna la mesh e quante
/// componenti ha scartato. Deterministico (radice = indice minore, ordine dei triangoli
/// preservato). Non scarta nulla se resta una sola componente o se tutte sono sotto soglia;
/// se non scarta nulla, la mesh e' restituita invariata.
pub fn drop_small_components(mesh: Mesh, min_volume: f64) -> (Mesh, usize) {
    let nv = mesh.vertices.len();
    if mesh.triangles.len() < 2 || min_volume.is_nan() || min_volume <= 0.0 {
        return (mesh, 0);
    }
    let mut parent: Vec<usize> = (0..nv).collect();
    for &[a, b, c] in &mesh.triangles {
        for (u, v) in [(a, b), (b, c)] {
            let ru = uf_find(&mut parent, u as usize);
            let rv = uf_find(&mut parent, v as usize);
            if ru != rv {
                parent[ru.max(rv)] = ru.min(rv);
            }
        }
    }
    let mut vol6 = vec![0.0f64; nv];
    let mut present = vec![false; nv];
    for &[a, b, c] in &mesh.triangles {
        let r = uf_find(&mut parent, a as usize);
        let (pa, pb, pc) = (
            mesh.vertices[a as usize],
            mesh.vertices[b as usize],
            mesh.vertices[c as usize],
        );
        vol6[r] += pa.dot(pb.cross(pc));
        present[r] = true;
    }
    let mut count = 0usize;
    let mut max_abs = 0.0f64;
    for r in 0..nv {
        if present[r] {
            count += 1;
            max_abs = max_abs.max((vol6[r] / 6.0).abs());
        }
    }
    if count <= 1 || max_abs < min_volume {
        return (mesh, 0);
    }
    let keep: Vec<bool> = (0..nv)
        .map(|r| present[r] && (vol6[r] / 6.0).abs() >= min_volume)
        .collect();
    let dropped = (0..nv).filter(|&r| present[r] && !keep[r]).count();
    if dropped == 0 {
        return (mesh, 0);
    }
    let mut tris: Vec<[u32; 3]> = Vec::with_capacity(mesh.triangles.len());
    let mut used = vec![false; nv];
    for &t in &mesh.triangles {
        if keep[uf_find(&mut parent, t[0] as usize)] {
            tris.push(t);
            for &i in &t {
                used[i as usize] = true;
            }
        }
    }
    let mut remap = vec![u32::MAX; nv];
    let mut verts = Vec::new();
    for (i, v) in mesh.vertices.iter().enumerate() {
        if used[i] {
            remap[i] = verts.len() as u32;
            verts.push(*v);
        }
    }
    for t in &mut tris {
        *t = [
            remap[t[0] as usize],
            remap[t[1] as usize],
            remap[t[2] as usize],
        ];
    }
    (Mesh::new(verts, tris), dropped)
}

/// Estrae la superficie `campo = 0` come mesh chiusa con normali uscenti.
pub fn field_to_mesh(f: &Sdf, g: &GridSpec) -> Result<Mesh, KernelError> {
    if !(g.cell.is_finite() && g.cell > 0.0) {
        return Err(KernelError::InvalidDimensions(
            "field cell must be finite and > 0",
        ));
    }
    let mut n = [0usize; 3];
    for a in 0..3 {
        let span = g.max[a] - g.min[a];
        if !(g.min[a].is_finite() && g.max[a].is_finite() && span > 0.0) {
            return Err(KernelError::InvalidDimensions(
                "field bounds must be finite",
            ));
        }
        let c = (span / g.cell).ceil();
        if c > 1.0e6 {
            return Err(KernelError::InvalidDimensions(
                "field grid exceeds max_cells",
            ));
        }
        n[a] = (c as usize).max(1);
    }
    let cells = n[0]
        .checked_mul(n[1])
        .and_then(|x| x.checked_mul(n[2]))
        .ok_or(KernelError::InvalidDimensions(
            "field grid exceeds max_cells",
        ))?;
    if cells > g.max_cells {
        return Err(KernelError::InvalidDimensions(
            "field grid exceeds max_cells",
        ));
    }

    let sy = n[2] + 1;
    let sx = (n[1] + 1) * sy;
    let mut vals = vec![0.0f64; (n[0] + 1) * sx];
    for i in 0..=n[0] {
        for j in 0..=n[1] {
            for k in 0..=n[2] {
                let p = [
                    g.min[0] + i as f64 * g.cell,
                    g.min[1] + j as f64 * g.cell,
                    g.min[2] + k as f64 * g.cell,
                ];
                vals[i * sx + j * sy + k] = f.eval(p);
            }
        }
    }

    // Offset dei 8 vertici di cella: bit 0 = x, bit 1 = y, bit 2 = z.
    let mut off = [0usize; 8];
    for (c, o) in off.iter_mut().enumerate() {
        *o = (c & 1) * sx + ((c >> 1) & 1) * sy + ((c >> 2) & 1);
    }
    // Tetraedri di Kuhn come indici di vertice di cella.
    let mut tets = [[0usize; 4]; 6];
    for (t, p) in tets.iter_mut().zip(PERMS.iter()) {
        let c1 = 1usize << p[0];
        let c2 = c1 | (1usize << p[1]);
        *t = [0, c1, c2, 7];
    }

    let mut b = Builder {
        vals: &vals,
        min: g.min,
        cell: g.cell,
        sx,
        sy,
        vertices: Vec::new(),
        triangles: Vec::new(),
        edges: HashMap::new(),
    };
    for i in 0..n[0] {
        for j in 0..n[1] {
            for k in 0..n[2] {
                let base = i * sx + j * sy + k;
                let mut neg = 0;
                for o in &off {
                    if vals[base + o] < 0.0 {
                        neg += 1;
                    }
                }
                if neg == 0 || neg == 8 {
                    continue;
                }
                for t in &tets {
                    b.tet([
                        base + off[t[0]],
                        base + off[t[1]],
                        base + off[t[2]],
                        base + off[t[3]],
                    ]);
                }
            }
        }
    }

    let mesh = Mesh::new(b.vertices, b.triangles);
    let chk = mesh.check_manifold();
    if !chk.is_valid_solid() {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sphere_at(r: f64, by: [f64; 3]) -> Sdf {
        Sdf::Translate {
            child: Box::new(Sdf::Sphere { r }),
            by,
        }
    }

    fn two_blobs() -> Sdf {
        Sdf::SmoothUnion {
            a: Box::new(sphere_at(6.0, [-4.1, 0.07, 0.03])),
            b: Box::new(sphere_at(6.0, [4.3, -0.05, 0.11])),
            k: 3.0,
        }
    }

    fn grid(half: f64, cell: f64) -> GridSpec {
        GridSpec {
            min: [-half - 0.013, -half - 0.027, -half - 0.041],
            max: [half, half, half],
            cell,
            max_cells: 50_000_000,
        }
    }

    fn sphere_volume(r: f64) -> f64 {
        4.0 / 3.0 * std::f64::consts::PI * r * r * r
    }

    #[test]
    fn sphere_has_signed_volume_and_is_valid_solid() {
        let r = 10.3;
        let f = sphere_at(r, [0.17, -0.31, 0.23]);
        let m = field_to_mesh(&f, &grid(14.0, 0.5)).expect("mesh");
        assert!(m.check_manifold().is_valid_solid());
        let v = m.signed_volume_mm3();
        assert!(v > 0.0, "normali non uscenti: {v}");
        let want = sphere_volume(r);
        assert!(((v - want) / want).abs() < 0.02, "volume {v} vs {want}");
    }

    #[test]
    fn smooth_union_is_valid_and_bigger_than_one_blob() {
        let m = field_to_mesh(&two_blobs(), &grid(16.0, 0.5)).expect("mesh");
        assert!(m.check_manifold().is_valid_solid());
        let v = m.signed_volume_mm3();
        let one = sphere_volume(6.0);
        assert!(v > one && v < 2.0 * one, "volume {v}, singola sfera {one}");
    }

    #[test]
    fn meshing_is_deterministic() {
        let g = grid(16.0, 0.5);
        let mut a = field_to_mesh(&two_blobs(), &g).expect("a");
        let mut b = field_to_mesh(&two_blobs(), &g).expect("b");
        assert_eq!(a, b);
        a.canonicalize();
        b.canonicalize();
        assert_eq!(a, b);
    }

    #[test]
    fn max_cells_is_enforced() {
        let mut g = grid(16.0, 0.5);
        g.max_cells = 1000;
        assert!(matches!(
            field_to_mesh(&two_blobs(), &g),
            Err(KernelError::InvalidDimensions(_))
        ));
    }

    #[test]
    fn canonicalize_keeps_field_mesh_valid_across_cells() {
        for cell in [1.0, 0.6, 0.35] {
            let mut m = field_to_mesh(&two_blobs(), &grid(16.0, cell)).expect("mesh");
            m.canonicalize();
            assert!(m.check_manifold().is_valid_solid(), "cell {cell}");
            assert!(m.signed_volume_mm3() > 0.0, "cell {cell}");
        }
    }

    /// Celle fini: informativo, stampa la validita' senza fallire.
    /// `cargo test -p forma-kernel --release field:: -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn canonicalize_fine_cells_report() {
        let f = sphere_at(4.0, [0.017, -0.031, 0.023]);
        for cell in [0.1, 0.05] {
            let g = GridSpec {
                min: [-6.013, -6.027, -6.041],
                max: [6.0, 6.0, 6.0],
                cell,
                max_cells: 50_000_000,
            };
            let mut m = field_to_mesh(&f, &g).expect("mesh");
            let before = m.check_manifold().is_valid_solid();
            let t = std::time::Instant::now();
            m.canonicalize();
            println!(
                "cell {cell}: tri {}, valido prima {before}, dopo {} ({:?}), volume {:.3} (analitico {:.3})",
                m.triangles.len(),
                m.check_manifold().is_valid_solid(),
                t.elapsed(),
                m.signed_volume_mm3(),
                sphere_volume(4.0)
            );
        }
    }

    /// Misura dei tempi su griglia 200^3:
    /// `cargo test -p forma-kernel --release field:: -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing_200_cubed() {
        let f = Sdf::SmoothUnion {
            a: Box::new(sphere_at(35.0, [-12.1, 0.07, 0.03])),
            b: Box::new(sphere_at(35.0, [12.3, -0.05, 0.11])),
            k: 10.0,
        };
        let g = GridSpec {
            min: [-50.013, -50.027, -50.041],
            max: [50.0, 50.0, 50.0],
            cell: 0.5,
            max_cells: 10_000_000,
        };
        let t0 = std::time::Instant::now();
        let mut m = field_to_mesh(&f, &g).expect("mesh");
        let t_mesh = t0.elapsed();
        let tris = m.triangles.len();
        println!(
            "prima di canonicalize: valido = {}",
            m.check_manifold().is_valid_solid()
        );
        let mut w = m.clone();
        let tw = std::time::Instant::now();
        w.weld_vertices(1e-5);
        println!(
            "weld_vertices: {:?}, valido = {}",
            tw.elapsed(),
            w.check_manifold().is_valid_solid()
        );
        let ts = std::time::Instant::now();
        w.stitch_t_junctions(5e-4);
        println!(
            "stitch_t_junctions: {:?}, valido = {}",
            ts.elapsed(),
            w.check_manifold().is_valid_solid()
        );
        let t1 = std::time::Instant::now();
        m.canonicalize();
        let t_canon = t1.elapsed();
        println!(
            "200^3: meshing {t_mesh:?}, canonicalize {t_canon:?}, {tris} triangoli, volume {:.1}",
            m.signed_volume_mm3()
        );
        println!(
            "dopo canonicalize: valido = {}",
            m.check_manifold().is_valid_solid()
        );
    }
}

#[cfg(test)]
mod ir_tests {
    use super::*;
    use crate::bounds::analytic_bounds;
    use crate::{FallbackMeshKernel, GeometryKernel};

    fn blob_solid(arena: &mut IrArena, cell: f64) -> NodeId {
        let s1 = arena.field_sphere(4.0).unwrap();
        let s2 = arena.field_sphere(4.0).unwrap();
        let s2 = arena.field_translate(s2, [5.0, 0.0, 0.0]).unwrap();
        let u = arena.field_smooth_union(s1, s2, 3.0).unwrap();
        arena.field_to_solid(u, cell).unwrap()
    }

    #[test]
    fn field_to_solid_node_gives_valid_solid_with_expected_volume() {
        let mut arena = IrArena::new();
        let s = arena.field_sphere(4.0).unwrap();
        let n = arena.field_to_solid(s, 0.25).unwrap();
        let m = FallbackMeshKernel::new().evaluate(&arena, n).unwrap();
        assert!(m.check_manifold().is_valid_solid());
        let want = 4.0 / 3.0 * std::f64::consts::PI * 64.0;
        assert!(
            (m.signed_volume_mm3() - want).abs() / want < 0.03,
            "{} vs {want}",
            m.signed_volume_mm3()
        );
    }

    #[test]
    fn field_to_solid_is_deterministic_across_kernels() {
        let mut arena = IrArena::new();
        let n = blob_solid(&mut arena, 0.5);
        let a = FallbackMeshKernel::new().evaluate(&arena, n).unwrap();
        let b = FallbackMeshKernel::new().evaluate(&arena, n).unwrap();
        assert_eq!(*a, *b);
    }

    #[test]
    fn analytic_bounds_contain_the_mesh() {
        let mut arena = IrArena::new();
        let n = blob_solid(&mut arena, 0.5);
        let m = FallbackMeshKernel::new().evaluate(&arena, n).unwrap();
        let b = analytic_bounds(&arena, n).unwrap().expect("bounds");
        let mb = m.aabb();
        let tol = 0.01;
        assert!(b.min.x <= mb.min.x + tol && b.max.x >= mb.max.x - tol);
        assert!(b.min.y <= mb.min.y + tol && b.max.y >= mb.max.y - tol);
        assert!(b.min.z <= mb.min.z + tol && b.max.z >= mb.max.z - tol);
    }

    #[test]
    fn max_cells_is_enforced_for_ir_nodes() {
        let mut arena = IrArena::new();
        let n = blob_solid(&mut arena, 0.5);
        assert_eq!(
            realize_field_solid(&arena, n, 100).unwrap_err(),
            KernelError::InvalidDimensions("field grid exceeds max_cells")
        );
    }

    #[test]
    fn bare_field_node_is_not_a_solid() {
        let mut arena = IrArena::new();
        let s = arena.field_sphere(1.0).unwrap();
        assert_eq!(
            FallbackMeshKernel::new().evaluate(&arena, s).unwrap_err(),
            KernelError::UnsupportedOp("field")
        );
    }
}

#[cfg(test)]
mod from_solid_tests {
    use super::*;
    use crate::{FallbackMeshKernel, GeometryKernel};

    fn box_field(arena: &mut IrArena) -> NodeId {
        let b = arena.box3(10.0, 8.0, 6.0, true);
        arena.field_from_solid(b).unwrap()
    }

    #[test]
    fn extent_is_the_solid_bbox() {
        let mut arena = IrArena::new();
        let f = box_field(&mut arena);
        let (lo, hi) = field_extent(&arena, f).unwrap();
        for i in 0..3 {
            let (l, h) = ([-5.0, -4.0, -3.0][i], [5.0, 4.0, 3.0][i]);
            assert!((lo[i] - l).abs() < 1e-9 && (hi[i] - h).abs() < 1e-9);
        }
    }

    #[test]
    fn roundtrip_is_valid_with_expected_volume() {
        let mut arena = IrArena::new();
        let f = box_field(&mut arena);
        let n = arena.field_to_solid(f, 0.37).unwrap();
        let m = FallbackMeshKernel::new().evaluate(&arena, n).unwrap();
        assert!(m.check_manifold().is_valid_solid());
        let v = m.signed_volume_mm3();
        assert!(((v - 480.0) / 480.0).abs() < 0.03, "volume {v}");
    }

    #[test]
    fn roundtrip_is_deterministic() {
        let mut arena = IrArena::new();
        let f = box_field(&mut arena);
        let n = arena.field_to_solid(f, 0.37).unwrap();
        let a = FallbackMeshKernel::new().evaluate(&arena, n).unwrap();
        let b = FallbackMeshKernel::new().evaluate(&arena, n).unwrap();
        assert_eq!(*a, *b);
        let c = realize_field_solid(&arena, n, HARD_MAX_CELLS).unwrap();
        assert_eq!(*a, c);
    }

    #[test]
    fn composes_with_translate_and_smooth_union() {
        let mut arena = IrArena::new();
        let f = box_field(&mut arena);
        let t = arena.field_translate(f, [2.0, 0.0, 0.0]).unwrap();
        let s = arena.field_sphere(3.0).unwrap();
        let s = arena.field_translate(s, [7.0, 0.3, 0.1]).unwrap();
        let u = arena.field_smooth_union(t, s, 2.0).unwrap();
        let n = arena.field_to_solid(u, 0.43).unwrap();
        let m = FallbackMeshKernel::new().evaluate(&arena, n).unwrap();
        assert!(m.check_manifold().is_valid_solid());
        assert!(m.signed_volume_mm3() > 480.0);
    }

    #[test]
    fn field_sources_are_rejected() {
        let mut arena = IrArena::new();
        let s = arena.field_sphere(1.0).unwrap();
        assert!(arena.field_from_solid(s).is_err());
    }
}

#[cfg(test)]
mod derived_field_tests {
    use super::*;
    use crate::{FallbackMeshKernel, GeometryKernel};

    fn sphere_volume(r: f64) -> f64 {
        4.0 / 3.0 * std::f64::consts::PI * r * r * r
    }

    fn mesh_of(arena: &IrArena, n: NodeId) -> Arc<Mesh> {
        FallbackMeshKernel::new().evaluate(arena, n).unwrap()
    }

    #[test]
    fn grow_and_shrink_move_the_surface() {
        for (delta, r) in [(1.0, 5.0), (-1.0, 3.0)] {
            let mut arena = IrArena::new();
            let s = arena.field_sphere(4.0).unwrap();
            let o = arena.field_offset(s, delta).unwrap();
            let n = arena.field_to_solid(o, 0.2).unwrap();
            let m = mesh_of(&arena, n);
            assert!(m.check_manifold().is_valid_solid(), "delta {delta}");
            let want = sphere_volume(r);
            let v = m.signed_volume_mm3();
            assert!(
                ((v - want) / want).abs() < 0.03,
                "delta {delta}: {v} vs {want}"
            );
        }
    }

    #[test]
    fn shell_has_the_volume_of_a_hollow_sphere() {
        let mut arena = IrArena::new();
        let s = arena.field_sphere(5.0).unwrap();
        let sh = arena.field_shell(s, 1.0).unwrap();
        let n = arena.field_to_solid(sh, 0.2).unwrap();
        let m = mesh_of(&arena, n);
        assert!(m.check_manifold().is_valid_solid());
        let want = sphere_volume(5.0) - sphere_volume(4.0);
        let v = m.signed_volume_mm3();
        assert!(((v - want) / want).abs() < 0.04, "{v} vs {want}");
    }

    #[test]
    fn noise_is_bounded_and_deterministic() {
        for i in -20..20 {
            let p = [i as f64 * 0.37, i as f64 * -0.11 + 0.3, i as f64 * 0.73];
            let a = value_noise(7, p);
            assert!(a.abs() <= 1.0, "{a}");
            assert_eq!(a.to_bits(), value_noise(7, p).to_bits());
        }
        assert_ne!(
            value_noise(1, [0.5, 0.5, 0.5]).to_bits(),
            value_noise(2, [0.5, 0.5, 0.5]).to_bits()
        );
    }

    #[test]
    fn displace_depends_on_seed_and_is_deterministic() {
        let mut arena = IrArena::new();
        let s = arena.field_sphere(4.0).unwrap();
        let mk = |arena: &mut IrArena, seed: i64| {
            let d = arena.field_displace(s, 0.6, 2.0, seed).unwrap();
            arena.field_to_solid(d, 0.2).unwrap()
        };
        let a = mk(&mut arena, 1);
        let b = mk(&mut arena, 2);
        let ma = mesh_of(&arena, a);
        let mb = mesh_of(&arena, b);
        assert!(ma.check_manifold().is_valid_solid());
        assert!(mb.check_manifold().is_valid_solid());
        assert_ne!(*ma, *mb);
        assert_eq!(*ma, *mesh_of(&arena, a));
    }

    #[test]
    fn lattice_is_a_valid_solid_inside_the_source() {
        let mut arena = IrArena::new();
        let s = arena.field_sphere(6.0).unwrap();
        let l = arena.field_lattice(s, 4.0, 1.2).unwrap();
        let n = arena.field_to_solid(l, 0.25).unwrap();
        let m = mesh_of(&arena, n);
        assert!(m.check_manifold().is_valid_solid());
        let v = m.signed_volume_mm3();
        assert!(v > 0.0 && v < sphere_volume(6.0), "{v}");
    }

    #[test]
    fn constructors_reject_bad_input() {
        let mut arena = IrArena::new();
        let s = arena.field_sphere(1.0).unwrap();
        let b = arena.box3(1.0, 1.0, 1.0, true);
        assert!(arena.field_offset(s, f64::NAN).is_err());
        assert!(arena.field_offset(b, 1.0).is_err());
        assert!(arena.field_shell(s, 0.0).is_err());
        assert!(arena.field_lattice(s, 0.0, 1.0).is_err());
        assert!(arena.field_displace(s, -1.0, 1.0, 0).is_err());
        assert!(arena.field_displace(s, 1.0, 0.0, 0).is_err());
        let o = arena.field_offset(s, 1.0).unwrap();
        assert!(arena.field_from_solid(o).is_err());
    }
}

#[cfg(test)]
mod fine_cell_tests {
    use super::*;

    /// Regressione: con celle < 0.2 mm i vertici su spigoli vicini cadevano sotto la soglia di weld
    /// di `canonicalize` e la mesh restava aperta (`lattice` con `quality: "normal"`).
    #[test]
    fn canonicalize_keeps_fine_lattice_valid() {
        let f = Sdf::Lattice {
            child: Box::new(Sdf::Sphere { r: 4.0 }),
            cell: 4.0,
            thickness: 0.8,
            kind: 0,
        };
        let g = GridSpec {
            min: [-5.013, -5.027, -5.041],
            max: [5.0, 5.0, 5.0],
            cell: 0.15,
            max_cells: 50_000_000,
        };
        let mut m = field_to_mesh(&f, &g).expect("mesh");
        assert!(m.check_manifold().is_valid_solid(), "prima di canonicalize");
        m.canonicalize();
        let chk = m.check_manifold();
        assert!(chk.is_valid_solid(), "dopo canonicalize: {chk:?}");
        assert!(m.signed_volume_mm3() > 0.0);
    }
}

#[cfg(test)]
mod small_component_tests {
    use super::*;

    fn sphere_mesh(r: f64, cell: f64) -> Mesh {
        let e = r + 2.0 * cell;
        let g = GridSpec {
            min: [-e - 0.013, -e - 0.027, -e - 0.041],
            max: [e, e, e],
            cell,
            max_cells: 50_000_000,
        };
        field_to_mesh(&Sdf::Sphere { r }, &g).expect("mesh")
    }

    fn merged(a: &Mesh, b: &Mesh, dx: f64) -> Mesh {
        let mut v = a.vertices.clone();
        let base = v.len() as u32;
        v.extend(b.vertices.iter().map(|p| Vec3::new(p.x + dx, p.y, p.z)));
        let mut t = a.triangles.clone();
        t.extend(
            b.triangles
                .iter()
                .map(|&[x, y, z]| [x + base, y + base, z + base]),
        );
        Mesh::new(v, t)
    }

    #[test]
    fn tiny_island_is_dropped_and_big_body_untouched() {
        let big = sphere_mesh(4.0, 0.2);
        let tiny = sphere_mesh(0.6, 0.2);
        let m = merged(&big, &tiny, 20.0);
        let (out, dropped) = drop_small_components(m.clone(), 2.0);
        assert_eq!(dropped, 1);
        assert_eq!(out.triangles.len(), big.triangles.len());
        assert!(out.check_manifold().is_valid_solid());
        assert!((out.signed_volume_mm3() - big.signed_volume_mm3()).abs() < 1e-9);
        // deterministico
        let (out2, _) = drop_small_components(m, 2.0);
        assert_eq!(out, out2);
    }

    #[test]
    fn nothing_to_drop_returns_identical_mesh() {
        let m = merged(&sphere_mesh(4.0, 0.2), &sphere_mesh(0.6, 0.2), 20.0);
        let (out, dropped) = drop_small_components(m.clone(), 0.001);
        assert_eq!(dropped, 0);
        assert_eq!(out, m);
    }

    #[test]
    fn all_components_below_threshold_are_kept() {
        let m = merged(&sphere_mesh(0.6, 0.2), &sphere_mesh(0.6, 0.2), 20.0);
        let (out, dropped) = drop_small_components(m.clone(), 1000.0);
        assert_eq!(dropped, 0);
        assert_eq!(out, m);
    }
}

#[cfg(test)]
mod tpms_tests {
    use super::*;

    /// `cargo test -p forma-kernel tpms_gradient_report -- --nocapture`
    #[test]
    fn tpms_gradient_report() {
        for kind in 1..=2u8 {
            let n = 80;
            let h = 1.0e-4;
            let (mut sum, mut lo, mut hi, mut cnt) = (0.0_f64, f64::MAX, 0.0_f64, 0usize);
            for i in 0..n {
                for j in 0..n {
                    for k in 0..n {
                        let t = std::f64::consts::TAU / n as f64;
                        let (x, y, z) = (i as f64 * t, j as f64 * t, k as f64 * t);
                        if tpms_raw(kind, x, y, z).abs() > 0.02 {
                            continue;
                        }
                        let gx =
                            (tpms_raw(kind, x + h, y, z) - tpms_raw(kind, x - h, y, z)) / (2.0 * h);
                        let gy =
                            (tpms_raw(kind, x, y + h, z) - tpms_raw(kind, x, y - h, z)) / (2.0 * h);
                        let gz =
                            (tpms_raw(kind, x, y, z + h) - tpms_raw(kind, x, y, z - h)) / (2.0 * h);
                        let g = (gx * gx + gy * gy + gz * gz).sqrt();
                        sum += g;
                        lo = lo.min(g);
                        hi = hi.max(g);
                        cnt += 1;
                    }
                }
            }
            let mean = sum / cnt as f64;
            println!(
                "kind {kind}: campioni {cnt}, gradiente medio {mean:.3}, min {lo:.3}, max {hi:.3}"
            );
            assert!(
                cnt > 100 && (0.5..3.0).contains(&mean),
                "kind {kind}: media {mean}"
            );
        }
    }

    #[test]
    fn tpms_sheet_is_a_wall_around_the_surface() {
        // Sulla superficie g = 0 il campo vale -thickness/2 (dentro la parete).
        let cell = 4.0;
        let w = std::f64::consts::TAU / cell;
        // Schwarz-P: cos(pi/2) * 3 = 0 in (pi/2, pi/2, pi/2) scalati.
        let p = [std::f64::consts::FRAC_PI_2 / w; 3];
        assert!((tpms_sheet(1, p, cell, 1.0) + 0.5).abs() < 1.0e-9);
        // Diamond: origine, g = 0.
        assert!((tpms_sheet(2, [0.0; 3], cell, 1.0) + 0.5).abs() < 1.0e-9);
    }
}

#[cfg(test)]
mod noise_tests {
    use super::*;

    fn range(f: &Sdf) -> (f64, f64) {
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        let mut x = -10.0;
        while x < 10.0 {
            let mut y = -10.0;
            while y < 10.0 {
                let mut z = -10.0;
                while z < 10.0 {
                    let v = f.eval([x, y, z]);
                    lo = lo.min(v);
                    hi = hi.max(v);
                    z += 1.3;
                }
                y += 1.3;
            }
            x += 1.3;
        }
        (lo, hi)
    }

    #[test]
    fn noise_and_worley_change_sign() {
        let n = Sdf::Noise {
            kind: 0,
            scale: 3.0,
            seed: 1,
            a: 1.0,
            b: 0.0,
        };
        let (lo, hi) = range(&n);
        assert!(lo < 0.0 && hi > 0.0, "value noise: {lo} .. {hi}");
        let w = Sdf::Noise {
            kind: 1,
            scale: 4.0,
            seed: 1,
            a: 1.0,
            b: 0.0,
        };
        let (lo, hi) = range(&w);
        assert!(lo < 0.0 && hi > 0.0, "worley: {lo} .. {hi}");
        assert!(lo >= -1.0 - 1.0e-9, "worley min {lo}");
    }

    #[test]
    fn noise_depends_on_seed_and_is_deterministic() {
        let a = Sdf::Noise {
            kind: 1,
            scale: 4.0,
            seed: 1,
            a: 1.0,
            b: 0.0,
        };
        let b = Sdf::Noise {
            kind: 1,
            scale: 4.0,
            seed: 2,
            a: 1.0,
            b: 0.0,
        };
        let p = [1.7, -2.3, 0.4];
        assert_eq!(a.eval(p).to_bits(), a.eval(p).to_bits());
        assert_ne!(a.eval(p).to_bits(), b.eval(p).to_bits());
    }
}

#[cfg(test)]
mod m48e_tests {
    use super::*;

    fn sphere(r: f64) -> Box<Sdf> {
        Box::new(Sdf::Sphere { r })
    }

    #[test]
    fn repeat_starts_at_origin_and_stops_after_count() {
        let f = Sdf::Repeat {
            child: sphere(1.0),
            axis: 0,
            period: 4.0,
            count: 3,
        };
        for x in [0.0, 4.0, 8.0] {
            assert!(f.eval([x, 0.0, 0.0]) < 0.0, "copy at {x}");
        }
        for x in [12.0, -4.0, 2.0] {
            assert!(f.eval([x, 0.0, 0.0]) > 0.0, "no copy at {x}");
        }
        let g = Sdf::Repeat {
            child: sphere(1.0),
            axis: 0,
            period: -4.0,
            count: 3,
        };
        assert!(g.eval([-8.0, 0.0, 0.0]) < 0.0);
        assert!(g.eval([4.0, 0.0, 0.0]) > 0.0);
    }

    #[test]
    fn mirror_is_symmetric_and_deterministic() {
        let f = Sdf::Mirror {
            child: Box::new(Sdf::Translate {
                child: sphere(1.0),
                by: [3.0, 0.0, 0.0],
            }),
            axis: 0,
            offset: 0.0,
        };
        assert!(f.eval([3.0, 0.0, 0.0]) < 0.0);
        assert!(f.eval([-3.0, 0.0, 0.0]) < 0.0);
        assert!(f.eval([0.0, 0.0, 0.0]) > 0.0);
        assert_eq!(
            f.eval([-2.5, 0.2, 0.1]).to_bits(),
            f.eval([2.5, 0.2, 0.1]).to_bits()
        );
    }

    #[test]
    fn extents_cover_repeat_and_mirror() {
        let mut a = IrArena::new();
        let s = a.field_sphere(1.0).unwrap();
        let rep = a.field_repeat(s, 0, 4.0, 3).unwrap();
        let (lo, hi) = field_extent(&a, rep).unwrap();
        assert_eq!((lo[0], hi[0]), (-1.0, 9.0));
        assert!(a.field_repeat(s, 0, 4.0, 1).unwrap() == s);
        let t = a.field_translate(s, [3.0, 0.0, 0.0]).unwrap();
        let m = a.field_mirror(t, 0, 0.0).unwrap();
        let (lo, hi) = field_extent(&a, m).unwrap();
        assert_eq!((lo[0], hi[0]), (-4.0, 4.0));
        let far = a.field_translate(s, [-5.0, 0.0, 0.0]).unwrap();
        let bad = a.field_mirror(far, 0, 0.0).unwrap();
        assert!(field_extent(&a, bad).is_err());
    }

    #[test]
    fn graded_lattice_is_thicker_where_asked() {
        let f = Sdf::LatticeGrad {
            child: Box::new(Sdf::Sphere { r: 1000.0 }),
            cell: 5.0,
            t0: 0.2,
            t1: 2.0,
            axis: 2,
            z0: 0.0,
            z1: 10.0,
            kind: 0,
        };
        let count = |z: f64| {
            let mut n = 0;
            let mut x = -5.0;
            while x < 5.0 {
                let mut y = -5.0;
                while y < 5.0 {
                    if f.eval([x, y, z]) < 0.0 {
                        n += 1;
                    }
                    y += 0.37;
                }
                x += 0.37;
            }
            n
        };
        assert!(count(10.0) > count(0.0), "thick end has more material");
        assert!(count(20.0) > count(0.0), "constant beyond the range");
    }
}
