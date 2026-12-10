// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Campo SDF + marching tetrahedra deterministico (nato come spike M-30a).
//!
//! `IrOp::FToSolid` valuta il sottografo di campo `F*` e ne estrae la superficie `campo = 0`.
//! Solo operazioni IEEE esatte (+, -, *, /, sqrt, abs, min, max): nessuna funzione trascendente.

use crate::{Aabb, KernelError, Mesh, Vec3};
use sloth_ir::{IrArena, IrOp, NodeId};
use sloth_spatial::Bvh;
use std::collections::HashMap;
use std::sync::Arc;

/// Albero SDF minimo per lo spike.
/// Segmento precalcolato per `Sdf::CurveDeform` con frame di Bishop (M-56).
#[derive(Debug, Clone)]
pub struct CurveSeg {
    pub a: [f64; 3],
    pub ab: [f64; 3],
    pub inv_len2: f64,
    pub len: f64,
    pub cum_start: f64,
    pub n: [f64; 3],
    pub b: [f64; 3],
}

/// Dati di un osso per `Sdf::Skin` (M-32d): segmento `a`-`b` in posa di riposo e matrice `m`
/// (trasformazione diretta riposo -> posa, 4x4 row-major `[f64; 16]` o `[[f64; 4]; 4]`).
#[derive(Debug, Clone)]
pub struct SkinBone {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub m: [[f64; 4]; 4],
}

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
    /// Distanza con segno di una mesh chiusa (BVH di sloth-spatial).
    Mesh(Arc<Bvh>),
    /// Mesh chiusa con regioni di colore (M-57): `full` da' la geometria, `parts` un BVH per
    /// regione (rgba) usato solo per scegliere il colore. Ordinato per rgba (determinismo).
    PaintedMesh {
        full: Arc<Bvh>,
        parts: Arc<Vec<(Arc<Bvh>, u32)>>,
    },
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
    /// Free-Form Deformation trilineare su griglia `n[0] x n[1] x n[2]` in `[min, max]` (M-32c).
    Ffd {
        child: Box<Sdf>,
        min: [f64; 3],
        max: [f64; 3],
        n: [u32; 3],
        offsets: Arc<Vec<[f64; 3]>>,
    },
    /// Linear Blend Skinning con pesi per distanza dal segmento osso `a`-`b` (M-32d).
    Skin {
        child: Box<Sdf>,
        bones: Arc<Vec<SkinBone>>,
        falloff: f64,
    },
    /// Specchio (M-48e), vedi `IrOp::FMirror`.
    Mirror {
        child: Box<Sdf>,
        axis: u8,
        offset: f64,
        union_both: bool,
    },
    /// Taglio planare netto (M-56).
    Clip {
        child: Box<Sdf>,
        normal: [f64; 3],
        offset: f64,
        keep_above: bool,
    },
    /// Rigonfiamento localizzato dove `mask <= 0` (M-56).
    Inflate {
        child: Box<Sdf>,
        mask: Box<Sdf>,
        amount: f64,
        falloff: f64,
    },
    /// Piega/incisione lungo `mask == 0` (M-56).
    Crease {
        child: Box<Sdf>,
        mask: Box<Sdf>,
        depth: f64,
        width: f64,
    },
    /// Deforma un campo lungo un percorso 3D (M-56).
    CurveDeform {
        child: Box<Sdf>,
        segs: Vec<CurveSeg>,
        axis: u8,
    },
    /// Offset variabile lineare lungo `axis` da `r0` (a `z0`) a `r1` (a `z1`) (M-54).
    VarOffset {
        child: Box<Sdf>,
        r0: f64,
        r1: f64,
        axis: u8,
        z0: f64,
        z1: f64,
    },
    /// Incisione di panel line lungo un percorso `Path3` (M-49).
    PanelCut {
        child: Box<Sdf>,
        segs: Vec<CurveSeg>,
        width: f64,
        depth: f64,
        bevel: f64,
    },
    /// Rilievo/incisione di `Shape2` lungo `Frame` (M-49).
    Emboss {
        child: Box<Sdf>,
        shape: sloth_geom2::Region,
        origin: [f64; 3],
        x_axis: [f64; 3],
        y_axis: [f64; 3],
        z_axis: [f64; 3],
        depth: f64,
        engrave: bool,
    },
    /// Timbro/heightmap proiettato tramite `Frame` (M-49).
    Stamp {
        child: Box<Sdf>,
        w: u32,
        h: u32,
        pixels: Vec<u8>,
        origin: [f64; 3],
        x_axis: [f64; 3],
        y_axis: [f64; 3],
        z_axis: [f64; 3],
        width: f64,
        height: f64,
        depth: f64,
        tiling: bool,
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
    /// Colore 0xRRGGBBAA su un sotto-albero (M-52): stessa distanza del figlio.
    Paint {
        child: Box<Sdf>,
        rgba: u32,
    },
    /// Colore solo dove `mask` e' <= 0 (M-42a): stessa distanza del figlio.
    PaintWhere {
        child: Box<Sdf>,
        mask: Box<Sdf>,
        rgba: u32,
    },
    /// Proiezione di una `Shape2` lungo un `Frame` entro `depth` (M-52d).
    PaintDecal {
        child: Box<Sdf>,
        region: Arc<sloth_geom2::Region>,
        bbox: Option<([f64; 2], [f64; 2])>,
        frame: [f64; 12],
        depth: f64,
        rgba: u32,
    },
    /// Gradiente Oklab tra `from` e `to` (M-42).
    PaintGradient {
        child: Box<Sdf>,
        p0: [f64; 3],
        p1: [f64; 3],
        from: u32,
        to: u32,
    },
    /// Colore dove la normale SDF e' entro `cos_angle` da `dir` (M-42).
    PaintByNormal {
        child: Box<Sdf>,
        dir: [f64; 3],
        cos_angle: f64,
        rgba: u32,
    },
    /// Colore su cavita' (`convex: false`) o spigoli esposti (`convex: true`) (M-42).
    PaintCurvature {
        child: Box<Sdf>,
        threshold: f64,
        convex: bool,
        rgba: u32,
    },
    /// Texture procedurale (`kind: 0=noise, 1=worley`) tra `from` e `to` (M-42).
    PaintTexture {
        child: Box<Sdf>,
        kind: u8,
        scale: f64,
        seed: u64,
        from: u32,
        to: u32,
    },
    /// 0 intersezione, 1 sottrazione, 2 unione.
    Bool {
        a: Box<Sdf>,
        b: Box<Sdf>,
        op: u8,
    },
}

/// Spostamento trilineare FFD `d(q)` nello spazio di riposo `q`.
fn ffd_disp(
    min: [f64; 3],
    max: [f64; 3],
    n: [u32; 3],
    offsets: &[[f64; 3]],
    q: [f64; 3],
) -> [f64; 3] {
    let mut u = [0.0f64; 3];
    let mut i0 = [0usize; 3];
    let mut i1 = [0usize; 3];
    for a in 0..3 {
        let span = max[a] - min[a];
        let na = n[a] as usize;
        if span <= 1e-12 || na <= 1 {
            u[a] = 0.0;
            i0[a] = 0;
            i1[a] = 0;
        } else {
            let t = ((q[a] - min[a]) / span).clamp(0.0, 1.0) * ((na - 1) as f64);
            let lo = (t.floor() as usize).min(na - 1);
            let hi = (lo + 1).min(na - 1);
            u[a] = t - lo as f64;
            i0[a] = lo;
            i1[a] = hi;
        }
    }
    let ny = n[1] as usize;
    let nz = n[2] as usize;
    let get = |ix: usize, iy: usize, iz: usize| -> [f64; 3] { offsets[(ix * ny + iy) * nz + iz] };
    let lerp3 = |a: [f64; 3], b: [f64; 3], t: f64| -> [f64; 3] {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    let c00 = lerp3(get(i0[0], i0[1], i0[2]), get(i1[0], i0[1], i0[2]), u[0]);
    let c10 = lerp3(get(i0[0], i1[1], i0[2]), get(i1[0], i1[1], i0[2]), u[0]);
    let c01 = lerp3(get(i0[0], i0[1], i1[2]), get(i1[0], i0[1], i1[2]), u[0]);
    let c11 = lerp3(get(i0[0], i1[1], i1[2]), get(i1[0], i1[1], i1[2]), u[0]);
    let c0 = lerp3(c00, c10, u[1]);
    let c1 = lerp3(c01, c11, u[1]);
    lerp3(c0, c1, u[2])
}

/// Inversione FFD con 3 iterazioni di punto fisso `q_{k+1} = p - d(q_k)`.
fn ffd_inverse(
    min: [f64; 3],
    max: [f64; 3],
    n: [u32; 3],
    offsets: &[[f64; 3]],
    p: [f64; 3],
) -> [f64; 3] {
    let mut q = p;
    for _ in 0..3 {
        let d = ffd_disp(min, max, n, offsets, q);
        q = [p[0] - d[0], p[1] - d[1], p[2] - d[2]];
    }
    q
}

fn mat4_mul_pt(m: &[[f64; 4]; 4], p: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

/// Spostamento skinning `d(q) = sum_i w_i(q) * (M_i * q - q)` con pesi per distanza dal segmento osso.
fn skin_disp(bones: &[SkinBone], falloff: f64, q: [f64; 3]) -> [f64; 3] {
    if bones.is_empty() {
        return [0.0; 3];
    }
    let inv_f2 = if falloff > 1e-12 {
        1.0 / (falloff * falloff)
    } else {
        1.0
    };
    let mut w_sum = 0.0;
    let mut disp = [0.0; 3];
    for bone in bones {
        let dist = seg_dist(q, bone.a, bone.b);
        let w = 1.0 / (1.0 + dist * dist * inv_f2);
        let tp = mat4_mul_pt(&bone.m, q);
        disp[0] += w * (tp[0] - q[0]);
        disp[1] += w * (tp[1] - q[1]);
        disp[2] += w * (tp[2] - q[2]);
        w_sum += w;
    }
    if w_sum > 1e-18 {
        [disp[0] / w_sum, disp[1] / w_sum, disp[2] / w_sum]
    } else {
        [0.0; 3]
    }
}

/// Inversione skinning con 3 iterazioni di punto fisso `q_{k+1} = p - d(q_k)`.
fn skin_inverse(bones: &[SkinBone], falloff: f64, p: [f64; 3]) -> [f64; 3] {
    let mut q = p;
    for _ in 0..3 {
        let d = skin_disp(bones, falloff, q);
        q = [p[0] - d[0], p[1] - d[1], p[2] - d[2]];
    }
    q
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
            Sdf::PaintedMesh { full, .. } => full.signed_distance(p),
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
                union_both,
            } => {
                let a = *axis as usize;
                if *union_both {
                    let mut q = p;
                    q[a] = 2.0 * offset - p[a];
                    child.eval(p).min(child.eval(q))
                } else {
                    let mut q = p;
                    q[a] = offset + (p[a] - offset).abs();
                    child.eval(q)
                }
            }
            Sdf::Clip {
                child,
                normal,
                offset,
                keep_above,
            } => {
                let d_plane = p[0] * normal[0] + p[1] * normal[1] + p[2] * normal[2] - offset;
                let clip_d = if *keep_above { -d_plane } else { d_plane };
                child.eval(p).max(clip_d)
            }
            Sdf::Inflate {
                child,
                mask,
                amount,
                falloff,
            } => {
                let m = mask.eval(p);
                if m >= *falloff {
                    child.eval(p)
                } else {
                    let t = 1.0 - (m / *falloff).clamp(0.0, 1.0);
                    let w = t * t * (3.0 - 2.0 * t);
                    child.eval(p) - amount * w
                }
            }
            Sdf::Crease {
                child,
                mask,
                depth,
                width,
            } => {
                let m = mask.eval(p).abs();
                if m >= *width * 3.0 {
                    child.eval(p)
                } else {
                    let u = m / *width;
                    let w = libm::exp(-u * u);
                    child.eval(p) + depth * w
                }
            }
            Sdf::CurveDeform { child, segs, axis } => {
                let q = curve_deform_map(segs, *axis, p);
                child.eval(q)
            }
            Sdf::VarOffset {
                child,
                r0,
                r1,
                axis,
                z0,
                z1,
            } => {
                let dz = z1 - z0;
                let t = if dz.abs() > 1e-12 {
                    ((p[*axis as usize] - z0) / dz).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                let r = r0 + (r1 - r0) * t;
                child.eval(p) - r
            }
            Sdf::PanelCut {
                child,
                segs,
                width,
                depth,
                bevel,
            } => {
                let d = min_dist_to_segs(segs, p);
                let hw = 0.5 * *width;
                if d >= hw + *bevel {
                    child.eval(p)
                } else {
                    let t = if d <= hw || *bevel <= 1e-12 {
                        1.0
                    } else {
                        1.0 - (d - hw) / *bevel
                    };
                    child.eval(p) + *depth * t
                }
            }
            Sdf::Emboss {
                child,
                shape,
                origin,
                x_axis,
                y_axis,
                z_axis,
                depth,
                engrave,
            } => {
                let delta = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
                let lz = dot3(delta, *z_axis);
                if lz.abs() > depth.abs() * 3.0 + 4.0 {
                    child.eval(p)
                } else {
                    let lx = dot3(delta, *x_axis);
                    let ly = dot3(delta, *y_axis);
                    let d2 = shape.signed_distance_mm([lx, ly]);
                    if d2 >= 0.8 {
                        child.eval(p)
                    } else {
                        let w = if d2 <= 0.0 { 1.0 } else { 1.0 - d2 / 0.8 };
                        let sign = if *engrave { 1.0 } else { -1.0 };
                        child.eval(p) + sign * *depth * w
                    }
                }
            }
            Sdf::Stamp {
                child,
                w,
                h,
                pixels,
                origin,
                x_axis,
                y_axis,
                z_axis,
                width,
                height,
                depth,
                tiling,
            } => {
                let delta = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
                let lz = dot3(delta, *z_axis);
                if lz.abs() > depth.abs() * 3.0 + 4.0 {
                    child.eval(p)
                } else {
                    let mut u = dot3(delta, *x_axis) / *width + 0.5;
                    let mut v = dot3(delta, *y_axis) / *height + 0.5;
                    if *tiling {
                        u = u.rem_euclid(1.0);
                        v = v.rem_euclid(1.0);
                    }
                    if !*tiling && (u < 0.0 || u > 1.0 || v < 0.0 || v > 1.0) {
                        child.eval(p)
                    } else {
                        let hval = sample_heightmap_bilinear(*w, *h, pixels, u, v);
                        child.eval(p) - *depth * hval
                    }
                }
            }
            Sdf::Warp {
                child,
                kind,
                axis,
                axis2,
                k,
                c,
            } => warp_eval(child, *kind, *axis, *axis2, *k, *c, p),
            Sdf::Ffd {
                child,
                min,
                max,
                n,
                offsets,
            } => {
                let q = ffd_inverse(*min, *max, *n, offsets, p);
                child.eval(q)
            }
            Sdf::Skin {
                child,
                bones,
                falloff,
            } => {
                let q = skin_inverse(bones, *falloff, p);
                child.eval(q)
            }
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
            Sdf::Paint { child, .. }
            | Sdf::PaintWhere { child, .. }
            | Sdf::PaintDecal { child, .. }
            | Sdf::PaintGradient { child, .. }
            | Sdf::PaintByNormal { child, .. }
            | Sdf::PaintCurvature { child, .. }
            | Sdf::PaintTexture { child, .. } => child.eval(p),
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

impl Sdf {
    fn paint_children(&self) -> Vec<&Sdf> {
        match self {
            Sdf::Translate { child, .. }
            | Sdf::Rotate { child, .. }
            | Sdf::Scale { child, .. }
            | Sdf::Offset { child, .. }
            | Sdf::Shell { child, .. }
            | Sdf::Lattice { child, .. }
            | Sdf::Displace { child, .. }
            | Sdf::Repeat { child, .. }
            | Sdf::Warp { child, .. }
            | Sdf::Ffd { child, .. }
            | Sdf::Skin { child, .. }
            | Sdf::Mirror { child, .. }
            | Sdf::Clip { child, .. }
            | Sdf::Inflate { child, .. }
            | Sdf::Crease { child, .. }
            | Sdf::CurveDeform { child, .. }
            | Sdf::VarOffset { child, .. }
            | Sdf::PanelCut { child, .. }
            | Sdf::Emboss { child, .. }
            | Sdf::Stamp { child, .. }
            | Sdf::LatticeGrad { child, .. }
            | Sdf::Paint { child, .. }
            | Sdf::PaintDecal { child, .. }
            | Sdf::PaintGradient { child, .. }
            | Sdf::PaintByNormal { child, .. }
            | Sdf::PaintCurvature { child, .. }
            | Sdf::PaintTexture { child, .. } => vec![child],
            Sdf::PaintWhere { child, mask, .. } => vec![child, mask],
            Sdf::SmoothUnion { a, b, .. }
            | Sdf::SmoothBool { a, b, .. }
            | Sdf::Bool { a, b, .. } => vec![a, b],
            _ => Vec::new(),
        }
    }

    /// `true` se l'albero contiene almeno un `Paint` (M-52).
    /// `true` se l'albero contiene una colorazione continua nello spazio (gradient/noise/worley).
    pub fn contains_continuous_paint(&self) -> bool {
        matches!(self, Sdf::PaintGradient { .. } | Sdf::PaintTexture { .. })
            || self
                .paint_children()
                .iter()
                .any(|c| c.contains_continuous_paint())
    }

    pub fn has_paint(&self) -> bool {
        matches!(
            self,
            Sdf::PaintedMesh { .. }
                | Sdf::Paint { .. }
                | Sdf::PaintWhere { .. }
                | Sdf::PaintDecal { .. }
                | Sdf::PaintGradient { .. }
                | Sdf::PaintByNormal { .. }
                | Sdf::PaintCurvature { .. }
                | Sdf::PaintTexture { .. }
        ) || self.paint_children().iter().any(|c| c.has_paint())
    }

    /// Regione (`0xRRGGBBAA`, 0 = nessun colore) della foglia dominante in `p` (M-52).
    /// Unione: vince il valore minore (a parita' `a`); intersezione: il maggiore;
    /// sottrazione: la faccia di taglio prende il colore dell'utensile.
    /// `Warp` non trasforma il punto (approssimato).
    pub fn region_at(&self, p: [f64; 3]) -> u32 {
        match self {
            Sdf::Paint { rgba, .. } => *rgba,
            Sdf::PaintWhere { child, mask, rgba } => {
                if mask.eval(p) <= 0.0 {
                    *rgba
                } else {
                    child.region_at(p)
                }
            }
            Sdf::PaintDecal {
                child,
                region,
                bbox,
                frame,
                depth,
                rgba,
            } => {
                let dx = p[0] - frame[0];
                let dy = p[1] - frame[1];
                let dz = p[2] - frame[2];
                let w = dx * frame[9] + dy * frame[10] + dz * frame[11];
                if w.abs() <= *depth {
                    let u = dx * frame[3] + dy * frame[4] + dz * frame[5];
                    let v = dx * frame[6] + dy * frame[7] + dz * frame[8];
                    let in_bbox = match bbox {
                        Some((lo, hi)) => u >= lo[0] && u <= hi[0] && v >= lo[1] && v <= hi[1],
                        None => false,
                    };
                    if in_bbox && region.contains_mm([u, v]) {
                        return *rgba;
                    }
                }
                child.region_at(p)
            }
            Sdf::PaintGradient {
                p0, p1, from, to, ..
            } => {
                let d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let len2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(1e-12);
                let t =
                    ((p[0] - p0[0]) * d[0] + (p[1] - p0[1]) * d[1] + (p[2] - p0[2]) * d[2]) / len2;
                crate::paint::mix_oklab(*from, *to, t)
            }
            Sdf::PaintByNormal {
                child,
                dir,
                cos_angle,
                rgba,
            } => {
                let h = 0.05;
                let gx = child.eval([p[0] + h, p[1], p[2]]) - child.eval([p[0] - h, p[1], p[2]]);
                let gy = child.eval([p[0], p[1] + h, p[2]]) - child.eval([p[0], p[1] - h, p[2]]);
                let gz = child.eval([p[0], p[1], p[2] + h]) - child.eval([p[0], p[1], p[2] - h]);
                let len = (gx * gx + gy * gy + gz * gz).sqrt();
                if len > 1e-12 && (gx * dir[0] + gy * dir[1] + gz * dir[2]) / len >= *cos_angle {
                    *rgba
                } else {
                    child.region_at(p)
                }
            }
            Sdf::PaintCurvature {
                child,
                threshold,
                convex,
                rgba,
            } => {
                let h = 0.35;
                let d0 = child.eval(p);
                let sum = child.eval([p[0] + h, p[1], p[2]])
                    + child.eval([p[0] - h, p[1], p[2]])
                    + child.eval([p[0], p[1] + h, p[2]])
                    + child.eval([p[0], p[1] - h, p[2]])
                    + child.eval([p[0], p[1], p[2] + h])
                    + child.eval([p[0], p[1], p[2] - h]);
                let lap = (sum - 6.0 * d0) / h;
                let hit = if *convex {
                    lap > *threshold
                } else {
                    lap < -*threshold
                };
                if hit { *rgba } else { child.region_at(p) }
            }
            Sdf::PaintTexture {
                kind,
                scale,
                seed,
                from,
                to,
                ..
            } => {
                let q = [p[0] / *scale, p[1] / *scale, p[2] / *scale];
                let t = if *kind == 0 {
                    (value_noise(*seed, q) * 0.5 + 0.5).clamp(0.0, 1.0)
                } else {
                    (worley_f1(*seed, q) / 1.2).clamp(0.0, 1.0)
                };
                crate::paint::mix_oklab(*from, *to, t)
            }
            Sdf::PaintedMesh { parts, .. } => {
                let mut best = 0u32;
                let mut best_d = f64::INFINITY;
                for (bvh, rgba) in parts.iter() {
                    let d = bvh.signed_distance(p).abs();
                    if d < best_d {
                        best_d = d;
                        best = *rgba;
                    }
                }
                best
            }
            Sdf::Translate { child, by } => {
                child.region_at([p[0] - by[0], p[1] - by[1], p[2] - by[2]])
            }
            Sdf::Rotate { child, inv } => child.region_at([
                inv[0][0] * p[0] + inv[0][1] * p[1] + inv[0][2] * p[2],
                inv[1][0] * p[0] + inv[1][1] * p[1] + inv[1][2] * p[2],
                inv[2][0] * p[0] + inv[2][1] * p[1] + inv[2][2] * p[2],
            ]),
            Sdf::Scale { child, f, .. } => child.region_at([p[0] / f[0], p[1] / f[1], p[2] / f[2]]),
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
                child.region_at(q)
            }
            Sdf::Mirror {
                child,
                axis,
                offset,
                union_both,
            } => {
                let a = *axis as usize;
                if *union_both {
                    let mut q = p;
                    q[a] = 2.0 * offset - p[a];
                    if child.eval(p) <= child.eval(q) {
                        child.region_at(p)
                    } else {
                        child.region_at(q)
                    }
                } else {
                    let mut q = p;
                    q[a] = offset + (p[a] - offset).abs();
                    child.region_at(q)
                }
            }
            Sdf::Clip { child, .. }
            | Sdf::Inflate { child, .. }
            | Sdf::Crease { child, .. }
            | Sdf::VarOffset { child, .. }
            | Sdf::PanelCut { child, .. }
            | Sdf::Emboss { child, .. }
            | Sdf::Stamp { child, .. } => child.region_at(p),
            Sdf::CurveDeform { child, segs, axis } => {
                let q = curve_deform_map(segs, *axis, p);
                child.region_at(q)
            }
            Sdf::Ffd {
                child,
                min,
                max,
                n,
                offsets,
            } => child.region_at(ffd_inverse(*min, *max, *n, offsets, p)),
            Sdf::Skin {
                child,
                bones,
                falloff,
            } => child.region_at(skin_inverse(bones, *falloff, p)),
            Sdf::Offset { child, .. }
            | Sdf::Shell { child, .. }
            | Sdf::Lattice { child, .. }
            | Sdf::Displace { child, .. }
            | Sdf::Warp { child, .. }
            | Sdf::LatticeGrad { child, .. } => child.region_at(p),
            Sdf::SmoothUnion { a, b, .. } => {
                if a.eval(p) <= b.eval(p) {
                    a.region_at(p)
                } else {
                    b.region_at(p)
                }
            }
            Sdf::Bool { a, b, op } => {
                let (da, db) = (a.eval(p), b.eval(p));
                let a_wins = match *op {
                    0 => da >= db,
                    1 => da >= -db,
                    _ => da <= db,
                };
                if a_wins {
                    a.region_at(p)
                } else {
                    b.region_at(p)
                }
            }
            Sdf::SmoothBool { a, b, op, .. } => {
                let (da, db) = (a.eval(p), b.eval(p));
                let a_wins = if *op == 0 { da >= db } else { da >= -db };
                if a_wins {
                    a.region_at(p)
                } else {
                    b.region_at(p)
                }
            }
            _ => 0,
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
        5 => {
            // Cono arrotondato canonico (asse z): sfera r1 in 0, sfera r2 in (0, 0, h).
            let (h, r1, r2) = (k[0], k[1], k[2]);
            let sl = (r1 - r2) / h;
            let co = (1.0 - sl * sl).sqrt();
            let q0 = (p[0] * p[0] + p[1] * p[1]).sqrt();
            let q1 = p[2];
            let kk = -sl * q0 + co * q1;
            if kk < 0.0 {
                (q0 * q0 + q1 * q1).sqrt() - r1
            } else if kk > co * h {
                (q0 * q0 + (q1 - h) * (q1 - h)).sqrt() - r2
            } else {
                co * q0 + sl * q1 - r1
            }
        }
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
        5 => {
            let rad = k[1].max(k[2]);
            Ok((
                [-rad, -rad, (-k[1]).min(k[0] - k[2])],
                [rad, rad, k[1].max(k[0] + k[2])],
            ))
        }
        _ => Err(KernelError::InvalidDimensions(
            "field_plane is unbounded: intersect it with a bounded field before field_to_solid",
        )),
    }
}

fn is_unbounded(arena: &IrArena, id: NodeId) -> bool {
    match &arena.get(id).op {
        IrOp::FPrim { kind: 4, .. } | IrOp::FNoise { .. } => true,
        IrOp::FPaint { child, .. }
        | IrOp::FPaintWhere { child, .. }
        | IrOp::FPaintDecal { child, .. }
        | IrOp::FPaintGradient { child, .. }
        | IrOp::FPaintByNormal { child, .. }
        | IrOp::FPaintCurvature { child, .. }
        | IrOp::FPaintTexture { child, .. }
        | IrOp::FClip { child, .. }
        | IrOp::FInflate { child, .. }
        | IrOp::FCrease { child, .. }
        | IrOp::FCurveDeform { child, .. }
        | IrOp::FVarOffset { child, .. }
        | IrOp::FPanelCut { child, .. }
        | IrOp::FEmboss { child, .. }
        | IrOp::FStamp { child, .. }
        | IrOp::FieldFfd { child, .. }
        | IrOp::FieldSkin { child, .. } => is_unbounded(arena, *child),
        _ => false,
    }
}

/// Valuta un campo deformato (M-32). twist: rotazione attorno a `axis` di `k * t` rad; taper:
/// scala trasversale `1 + k * t`; bend: arco di curvatura `|k|` nel piano (`axis`, `axis2`);
/// draft: offset lineare `k * (t - c)`. Solo operazioni IEEE esatte e `libm`.
fn norm3(v: [f64; 3]) -> [f64; 3] {
    let l = libm::sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    if l > 1e-12 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn build_curve_segs(
    raw: &[[f64; 3]],
    closed: bool,
    up: [f64; 3],
) -> Result<Vec<CurveSeg>, KernelError> {
    let mut pts: Vec<[f64; 3]> = Vec::with_capacity(raw.len() + 1);
    for p in raw {
        if pts.last().is_none_or(|q| {
            let dx = p[0] - q[0];
            let dy = p[1] - q[1];
            let dz = p[2] - q[2];
            dx * dx + dy * dy + dz * dz > 1e-18
        }) {
            pts.push(*p);
        }
    }
    if closed && pts.len() >= 2 {
        let first = pts[0];
        let last = *pts.last().unwrap();
        let dx = first[0] - last[0];
        let dy = first[1] - last[1];
        let dz = first[2] - last[2];
        if dx * dx + dy * dy + dz * dz > 1e-18 {
            pts.push(first);
        }
    }
    if pts.len() < 2 {
        return Err(KernelError::InvalidDimensions(
            "curve_deform path needs at least 2 distinct points",
        ));
    }
    let mut segs = Vec::with_capacity(pts.len() - 1);
    let up_n = norm3(up);
    let mut prev_n = [0.0; 3];
    let mut cum = 0.0;
    for i in 0..pts.len() - 1 {
        let a = pts[i];
        let b_pt = pts[i + 1];
        let ab = [b_pt[0] - a[0], b_pt[1] - a[1], b_pt[2] - a[2]];
        let len2 = dot3(ab, ab);
        let len = libm::sqrt(len2);
        let t = [ab[0] / len, ab[1] / len, ab[2] / len];
        let n = if i == 0 {
            let ref_up = if dot3(t, up_n).abs() > 0.99 {
                if t[0].abs() < 0.9 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                }
            } else {
                up_n
            };
            norm3(cross3(ref_up, t))
        } else {
            let proj = [
                prev_n[0] - dot3(prev_n, t) * t[0],
                prev_n[1] - dot3(prev_n, t) * t[1],
                prev_n[2] - dot3(prev_n, t) * t[2],
            ];
            let pl2 = dot3(proj, proj);
            if pl2 > 1e-12 {
                let inv = 1.0 / libm::sqrt(pl2);
                [proj[0] * inv, proj[1] * inv, proj[2] * inv]
            } else {
                let ref_up = if t[0].abs() < 0.9 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                norm3(cross3(ref_up, t))
            }
        };
        let b_vec = cross3(t, n);
        prev_n = n;
        segs.push(CurveSeg {
            a,
            ab,
            inv_len2: 1.0 / len2,
            len,
            cum_start: cum,
            n,
            b: b_vec,
        });
        cum += len;
    }
    Ok(segs)
}

fn min_dist_to_segs(segs: &[CurveSeg], p: [f64; 3]) -> f64 {
    let mut best_d2 = f64::INFINITY;
    for seg in segs {
        let ap = [p[0] - seg.a[0], p[1] - seg.a[1], p[2] - seg.a[2]];
        let u = (dot3(ap, seg.ab) * seg.inv_len2).clamp(0.0, 1.0);
        let dx = ap[0] - u * seg.ab[0];
        let dy = ap[1] - u * seg.ab[1];
        let dz = ap[2] - u * seg.ab[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < best_d2 {
            best_d2 = d2;
        }
    }
    libm::sqrt(best_d2)
}

fn sample_heightmap_bilinear(w: u32, h: u32, pixels: &[u8], u: f64, v: f64) -> f64 {
    let fx = (u.clamp(0.0, 1.0) * ((w - 1) as f64)).clamp(0.0, (w - 1) as f64);
    let fy = (v.clamp(0.0, 1.0) * ((h - 1) as f64)).clamp(0.0, (h - 1) as f64);
    let x0 = (fx.floor() as usize).min(w as usize - 1);
    let y0 = (fy.floor() as usize).min(h as usize - 1);
    let x1 = (x0 + 1).min(w as usize - 1);
    let y1 = (y0 + 1).min(h as usize - 1);
    let tx = fx - x0 as f64;
    let ty = fy - y0 as f64;
    let nu = w as usize;
    let p00 = pixels[y0 * nu + x0] as f64 / 255.0;
    let p10 = pixels[y0 * nu + x1] as f64 / 255.0;
    let p01 = pixels[y1 * nu + x0] as f64 / 255.0;
    let p11 = pixels[y1 * nu + x1] as f64 / 255.0;
    let a = p00 + (p10 - p00) * tx;
    let b = p01 + (p11 - p01) * tx;
    a + (b - a) * ty
}

fn curve_deform_map(segs: &[CurveSeg], axis: u8, p: [f64; 3]) -> [f64; 3] {
    let mut best_d2 = f64::INFINITY;
    let mut best_i = 0usize;
    let mut best_u = 0.0f64;
    for (i, seg) in segs.iter().enumerate() {
        let ap = [p[0] - seg.a[0], p[1] - seg.a[1], p[2] - seg.a[2]];
        let u = (dot3(ap, seg.ab) * seg.inv_len2).clamp(0.0, 1.0);
        let dx = ap[0] - u * seg.ab[0];
        let dy = ap[1] - u * seg.ab[1];
        let dz = ap[2] - u * seg.ab[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < best_d2 {
            best_d2 = d2;
            best_i = i;
            best_u = u;
        }
    }
    let seg = &segs[best_i];
    let mut s = seg.cum_start + best_u * seg.len;
    if best_i == 0 && best_u == 0.0 {
        let ap = [p[0] - seg.a[0], p[1] - seg.a[1], p[2] - seg.a[2]];
        let proj = dot3(ap, seg.ab) / seg.len;
        if proj < 0.0 {
            s += proj;
        }
    } else if best_i + 1 == segs.len() && best_u == 1.0 {
        let end = [
            seg.a[0] + seg.ab[0],
            seg.a[1] + seg.ab[1],
            seg.a[2] + seg.ab[2],
        ];
        let bp = [p[0] - end[0], p[1] - end[1], p[2] - end[2]];
        let proj = dot3(bp, seg.ab) / seg.len;
        if proj > 0.0 {
            s += proj;
        }
    }
    let q = [
        seg.a[0] + best_u * seg.ab[0],
        seg.a[1] + best_u * seg.ab[1],
        seg.a[2] + best_u * seg.ab[2],
    ];
    let delta = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let u_c = dot3(delta, seg.n);
    let v_c = dot3(delta, seg.b);
    match axis {
        0 => [s, u_c, v_c],
        1 => [v_c, s, u_c],
        _ => [u_c, v_c, s],
    }
}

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
pub(crate) fn value_noise(seed: u64, p: [f64; 3]) -> f64 {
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
pub(crate) fn worley_f1(seed: u64, p: [f64; 3]) -> f64 {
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
        let mut cache: HashMap<sloth_ir::IrHash, Sdf> = HashMap::new();
        Self::from_ir_cached(arena, id, solids, &mut cache)
    }

    fn from_ir_cached(
        arena: &IrArena,
        id: NodeId,
        solids: &mut dyn FnMut(NodeId) -> Result<Arc<Mesh>, KernelError>,
        cache: &mut HashMap<sloth_ir::IrHash, Sdf>,
    ) -> Result<Sdf, KernelError> {
        let hash = arena.get(id).hash;
        if let Some(hit) = cache.get(&hash) {
            return Ok(hit.clone());
        }
        let sdf = {
            let depth = FIELD_DEPTH.with(|c| {
                let v = c.get() + 1;
                c.set(v);
                v
            });
            let r = if depth > MAX_FIELD_DEPTH {
                Err(KernelError::InvalidDimensions(
                    "field tree too deep (max 4096 nested nodes)",
                ))
            } else {
                stacker::maybe_grow(256 * 1024, 8 * 1024 * 1024, || {
                    Self::from_ir_uncached(arena, id, solids, cache)
                })
            };
            FIELD_DEPTH.with(|c| c.set(c.get() - 1));
            r?
        };
        cache.insert(hash, sdf.clone());
        Ok(sdf)
    }

    fn from_ir_uncached(
        arena: &IrArena,
        id: NodeId,
        solids: &mut dyn FnMut(NodeId) -> Result<Arc<Mesh>, KernelError>,
        cache: &mut HashMap<sloth_ir::IrHash, Sdf>,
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    by: *offset,
                })
            }
            IrOp::FPaintWhere {
                child,
                region,
                rgba,
            } => Ok(Sdf::PaintWhere {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                mask: Box::new(Sdf::from_ir_cached(arena, *region, solids, cache)?),
                rgba: *rgba,
            }),
            IrOp::FPaintDecal {
                child,
                shape,
                frame,
                rgba,
                depth,
            } => {
                let region = Arc::new(crate::region::realize_region(arena, *shape)?);
                let bbox = region.bbox_mm();
                Ok(Sdf::PaintDecal {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    region,
                    bbox,
                    frame: *frame,
                    depth: *depth,
                    rgba: *rgba,
                })
            }
            IrOp::FPaint { child, rgba } => Ok(Sdf::Paint {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                rgba: *rgba,
            }),
            IrOp::FPaintGradient {
                child,
                p0,
                p1,
                axis,
                use_axis,
                from,
                to,
            } => {
                let (q0, q1) = if *use_axis {
                    let (lo, hi) = field_extent(arena, *child)?;
                    let a = *axis as usize;
                    let mut s = [0.0; 3];
                    let mut e = [0.0; 3];
                    s[a] = lo[a];
                    e[a] = if (hi[a] - lo[a]).abs() > 1e-12 {
                        hi[a]
                    } else {
                        lo[a] + 1.0
                    };
                    (s, e)
                } else {
                    (*p0, *p1)
                };
                Ok(Sdf::PaintGradient {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    p0: q0,
                    p1: q1,
                    from: *from,
                    to: *to,
                })
            }
            IrOp::FPaintByNormal {
                child,
                dir,
                cos_angle,
                rgba,
            } => Ok(Sdf::PaintByNormal {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                dir: *dir,
                cos_angle: *cos_angle,
                rgba: *rgba,
            }),
            IrOp::FPaintCurvature {
                child,
                threshold,
                convex,
                rgba,
            } => Ok(Sdf::PaintCurvature {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                threshold: *threshold,
                convex: *convex,
                rgba: *rgba,
            }),
            IrOp::FPaintTexture {
                child,
                kind,
                scale,
                seed,
                from,
                to,
            } => Ok(Sdf::PaintTexture {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                kind: *kind,
                scale: *scale,
                seed: *seed as u64,
                from: *from,
                to: *to,
            }),
            IrOp::FRotate { child, angles } => {
                if angles.iter().any(|a| !a.is_finite()) {
                    return Err(KernelError::InvalidDimensions(
                        "field rotation must be finite",
                    ));
                }
                let r = rot_xyz(*angles);
                let inv = std::array::from_fn(|i| std::array::from_fn(|j| r[j][i]));
                Ok(Sdf::Rotate {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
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
                    a: Box::new(Sdf::from_ir_cached(arena, *a, solids, cache)?),
                    b: Box::new(Sdf::from_ir_cached(arena, *b, solids, cache)?),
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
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
                    let sel = Sdf::from_ir_cached(arena, *o, solids, cache)?;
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
                    let sel = Sdf::from_ir_cached(arena, *o, solids, cache)?;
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
                    a: Box::new(Sdf::from_ir_cached(arena, *a, solids, cache)?),
                    b: Box::new(Sdf::from_ir_cached(arena, *b, solids, cache)?),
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    axis: *axis,
                    period: *period,
                    count: *count,
                })
            }
            IrOp::FMirror {
                child,
                axis,
                offset,
                union_both,
            } => {
                if !(offset.is_finite() && *axis <= 2) {
                    return Err(KernelError::InvalidDimensions(
                        "mirror needs a finite offset and a valid axis",
                    ));
                }
                Ok(Sdf::Mirror {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    axis: *axis,
                    offset: *offset,
                    union_both: *union_both,
                })
            }
            IrOp::FClip {
                child,
                normal,
                offset,
                keep_above,
            } => Ok(Sdf::Clip {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                normal: *normal,
                offset: *offset,
                keep_above: *keep_above,
            }),
            IrOp::FInflate {
                child,
                mask,
                amount,
                falloff,
            } => Ok(Sdf::Inflate {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                mask: Box::new(Sdf::from_ir_cached(arena, *mask, solids, cache)?),
                amount: *amount,
                falloff: *falloff,
            }),
            IrOp::FCrease {
                child,
                mask,
                depth,
                width,
            } => Ok(Sdf::Crease {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                mask: Box::new(Sdf::from_ir_cached(arena, *mask, solids, cache)?),
                depth: *depth,
                width: *width,
            }),
            IrOp::FCurveDeform {
                child,
                path,
                axis,
                up,
            } => {
                let (points, closed) = match &arena.get(*path).op {
                    IrOp::Path { points, closed, .. } => (points.as_slice(), *closed),
                    _ => {
                        return Err(KernelError::InvalidDimensions(
                            "curve_deform expects a Path3",
                        ));
                    }
                };
                let segs = build_curve_segs(points, closed, *up)?;
                Ok(Sdf::CurveDeform {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    segs,
                    axis: *axis,
                })
            }
            IrOp::FVarOffset {
                child,
                r0,
                r1,
                axis,
                z0,
                z1,
            } => Ok(Sdf::VarOffset {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                r0: *r0,
                r1: *r1,
                axis: *axis,
                z0: *z0,
                z1: *z1,
            }),
            IrOp::FPanelCut {
                child,
                path,
                width,
                depth,
                bevel,
            } => {
                let (points, closed) = match &arena.get(*path).op {
                    IrOp::Path { points, closed, .. } => (points.as_slice(), *closed),
                    _ => return Err(KernelError::InvalidDimensions("panel_cut expects a Path3")),
                };
                let segs = build_curve_segs(points, closed, [0.0, 0.0, 1.0])?;
                Ok(Sdf::PanelCut {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    segs,
                    width: *width,
                    depth: *depth,
                    bevel: *bevel,
                })
            }
            IrOp::FEmboss {
                child,
                shape,
                origin,
                x_axis,
                y_axis,
                z_axis,
                depth,
                engrave,
            } => {
                let reg = crate::region::realize_region(arena, *shape)?;
                Ok(Sdf::Emboss {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    shape: reg,
                    origin: *origin,
                    x_axis: *x_axis,
                    y_axis: *y_axis,
                    z_axis: *z_axis,
                    depth: *depth,
                    engrave: *engrave,
                })
            }
            IrOp::FStamp {
                child,
                w,
                h,
                pixels,
                origin,
                x_axis,
                y_axis,
                z_axis,
                width,
                height,
                depth,
                tiling,
            } => Ok(Sdf::Stamp {
                child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                w: *w,
                h: *h,
                pixels: pixels.clone(),
                origin: *origin,
                x_axis: *x_axis,
                y_axis: *y_axis,
                z_axis: *z_axis,
                width: *width,
                height: *height,
                depth: *depth,
                tiling: *tiling,
            }),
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    kind: *kind,
                    axis: *axis,
                    axis2: *axis2,
                    k: *k,
                    c: *c,
                })
            }
            IrOp::FieldFfd {
                child,
                min,
                max,
                n,
                offsets,
            } => {
                let expected = (n[0] as usize)
                    .checked_mul(n[1] as usize)
                    .and_then(|v| v.checked_mul(n[2] as usize))
                    .unwrap_or(0);
                if n.contains(&0)
                    || expected != offsets.len()
                    || min.iter().chain(max.iter()).any(|v| !v.is_finite())
                    || (0..3).any(|i| min[i] > max[i])
                    || offsets.iter().flatten().any(|v| !v.is_finite())
                {
                    return Err(KernelError::InvalidDimensions(
                        "ffd needs finite bounds, non-empty grid dimensions and matching offsets",
                    ));
                }
                Ok(Sdf::Ffd {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    min: *min,
                    max: *max,
                    n: *n,
                    offsets: Arc::new(offsets.clone()),
                })
            }
            IrOp::FieldSkin {
                child,
                bones,
                falloff,
            } => {
                if !(falloff.is_finite() && *falloff > 0.0) {
                    return Err(KernelError::InvalidDimensions(
                        "skin falloff must be finite and > 0",
                    ));
                }
                let mut conv = Vec::with_capacity(bones.len());
                for b in bones {
                    if b.a.iter().chain(b.b.iter()).any(|v| !v.is_finite())
                        || b.m.0.iter().any(|v| !v.is_finite())
                    {
                        return Err(KernelError::InvalidDimensions(
                            "skin bone endpoints and transform must be finite",
                        ));
                    }
                    conv.push(SkinBone {
                        a: b.a,
                        b: b.b,
                        m: [
                            [b.m.0[0], b.m.0[1], b.m.0[2], b.m.0[3]],
                            [b.m.0[4], b.m.0[5], b.m.0[6], b.m.0[7]],
                            [b.m.0[8], b.m.0[9], b.m.0[10], b.m.0[11]],
                            [b.m.0[12], b.m.0[13], b.m.0[14], b.m.0[15]],
                        ],
                    });
                }
                Ok(Sdf::Skin {
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
                    bones: Arc::new(conv),
                    falloff: *falloff,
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
                    child: Box::new(Sdf::from_ir_cached(arena, *child, solids, cache)?),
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
                a: Box::new(Sdf::from_ir_cached(arena, *a, solids, cache)?),
                b: Box::new(Sdf::from_ir_cached(arena, *b, solids, cache)?),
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
                Ok(
                    if mesh.regions.len() == mesh.triangles.len()
                        && mesh.regions.iter().any(|r| *r != 0)
                    {
                        let mut by: std::collections::BTreeMap<u32, Vec<[u32; 3]>> =
                            std::collections::BTreeMap::new();
                        for (tri, r) in mesh.triangles.iter().zip(mesh.regions.iter()) {
                            by.entry(*r).or_default().push(*tri);
                        }
                        let mut parts = Vec::with_capacity(by.len());
                        for (r, tris) in by {
                            let b =
                                Bvh::new(&verts, &tris).map_err(KernelError::InvalidDimensions)?;
                            parts.push((Arc::new(b), r));
                        }
                        Sdf::PaintedMesh {
                            full: Arc::new(bvh),
                            parts: Arc::new(parts),
                        }
                    } else {
                        Sdf::Mesh(Arc::new(bvh))
                    },
                )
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
        IrOp::FPaint { child, .. }
        | IrOp::FPaintWhere { child, .. }
        | IrOp::FPaintDecal { child, .. }
        | IrOp::FPaintGradient { child, .. }
        | IrOp::FPaintByNormal { child, .. }
        | IrOp::FPaintCurvature { child, .. }
        | IrOp::FPaintTexture { child, .. } => field_extent(arena, *child),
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
            union_both,
        } => {
            let (mut lo, mut hi) = field_extent(arena, *child)?;
            let a = *axis as usize;
            if *union_both {
                let m_lo = 2.0 * *offset - hi[a];
                let m_hi = 2.0 * *offset - lo[a];
                lo[a] = lo[a].min(m_lo);
                hi[a] = hi[a].max(m_hi);
                Ok((lo, hi))
            } else {
                if hi[a] < *offset {
                    return Err(KernelError::InvalidDimensions(
                        "symmetric: the field lies entirely below `offset`, nothing to mirror",
                    ));
                }
                lo[a] = 2.0 * *offset - hi[a];
                Ok((lo, hi))
            }
        }
        IrOp::FClip { child, .. } => field_extent(arena, *child),
        IrOp::FInflate { child, amount, .. } => {
            let (lo, hi) = field_extent(arena, *child)?;
            let pad = amount.abs();
            Ok((
                [lo[0] - pad, lo[1] - pad, lo[2] - pad],
                [hi[0] + pad, hi[1] + pad, hi[2] + pad],
            ))
        }
        IrOp::FCrease { child, depth, .. } => {
            let (lo, hi) = field_extent(arena, *child)?;
            let pad = depth.abs();
            Ok((
                [lo[0] - pad, lo[1] - pad, lo[2] - pad],
                [hi[0] + pad, hi[1] + pad, hi[2] + pad],
            ))
        }
        IrOp::FCurveDeform {
            child, path, axis, ..
        } => {
            let (clo, chi) = field_extent(arena, *child)?;
            let a = *axis as usize;
            let t1 = (a + 1) % 3;
            let t2 = (a + 2) % 3;
            let r1 = clo[t1].abs().max(chi[t1].abs());
            let r2 = clo[t2].abs().max(chi[t2].abs());
            let pts = match &arena.get(*path).op {
                IrOp::Path { points, .. } => points,
                _ => {
                    return Err(KernelError::InvalidDimensions(
                        "curve_deform expects a Path3",
                    ));
                }
            };
            let mut path_len = 0.0f64;
            for w in pts.windows(2) {
                let d = [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]];
                path_len += libm::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            }
            let axial_pad = (-clo[a]).max(0.0).max((chi[a] - path_len).max(0.0));
            let pad = libm::sqrt(r1 * r1 + r2 * r2) + axial_pad + 1.0;
            let mut plo = [f64::INFINITY; 3];
            let mut phi = [f64::NEG_INFINITY; 3];
            for pt in pts {
                for c in 0..3 {
                    if pt[c] < plo[c] {
                        plo[c] = pt[c];
                    }
                    if pt[c] > phi[c] {
                        phi[c] = pt[c];
                    }
                }
            }
            Ok((
                [plo[0] - pad, plo[1] - pad, plo[2] - pad],
                [phi[0] + pad, phi[1] + pad, phi[2] + pad],
            ))
        }
        IrOp::FVarOffset { child, r0, r1, .. } => {
            let (lo, hi) = field_extent(arena, *child)?;
            let pad = r0.max(*r1).max(0.0);
            Ok((
                [lo[0] - pad, lo[1] - pad, lo[2] - pad],
                [hi[0] + pad, hi[1] + pad, hi[2] + pad],
            ))
        }
        IrOp::FPanelCut { child, depth, .. } => {
            let (lo, hi) = field_extent(arena, *child)?;
            let pad = depth.abs();
            Ok((
                [lo[0] - pad, lo[1] - pad, lo[2] - pad],
                [hi[0] + pad, hi[1] + pad, hi[2] + pad],
            ))
        }
        IrOp::FEmboss {
            child,
            depth,
            engrave,
            ..
        } => {
            let (lo, hi) = field_extent(arena, *child)?;
            let pad = if *engrave { 0.0 } else { depth.abs() + 0.5 };
            Ok((
                [lo[0] - pad, lo[1] - pad, lo[2] - pad],
                [hi[0] + pad, hi[1] + pad, hi[2] + pad],
            ))
        }
        IrOp::FStamp { child, depth, .. } => {
            let (lo, hi) = field_extent(arena, *child)?;
            let pad = depth.abs() + 0.5;
            Ok((
                [lo[0] - pad, lo[1] - pad, lo[2] - pad],
                [hi[0] + pad, hi[1] + pad, hi[2] + pad],
            ))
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
        IrOp::FieldFfd { child, offsets, .. } => {
            let (lo, hi) = field_extent(arena, *child)?;
            let mut min_off = [0.0f64; 3];
            let mut max_off = [0.0f64; 3];
            for off in offsets {
                for i in 0..3 {
                    min_off[i] = min_off[i].min(off[i]);
                    max_off[i] = max_off[i].max(off[i]);
                }
            }
            Ok((
                std::array::from_fn(|i| lo[i] + min_off[i]),
                std::array::from_fn(|i| hi[i] + max_off[i]),
            ))
        }
        IrOp::FieldSkin { child, bones, .. } => {
            let (lo, hi) = field_extent(arena, *child)?;
            if bones.is_empty() {
                return Ok((lo, hi));
            }
            let mut nlo = lo;
            let mut nhi = hi;
            for b in bones {
                for m in 0..8usize {
                    let c = [
                        if m & 1 == 0 { lo[0] } else { hi[0] },
                        if m & 2 == 0 { lo[1] } else { hi[1] },
                        if m & 4 == 0 { lo[2] } else { hi[2] },
                    ];
                    let bm = [
                        [b.m.0[0], b.m.0[1], b.m.0[2], b.m.0[3]],
                        [b.m.0[4], b.m.0[5], b.m.0[6], b.m.0[7]],
                        [b.m.0[8], b.m.0[9], b.m.0[10], b.m.0[11]],
                        [b.m.0[12], b.m.0[13], b.m.0[14], b.m.0[15]],
                    ];
                    let tc = mat4_mul_pt(&bm, c);
                    for i in 0..3 {
                        nlo[i] = nlo[i].min(tc[i]);
                        nhi[i] = nhi[i].max(tc[i]);
                    }
                }
            }
            Ok((nlo, nhi))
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
/// Zona di dettaglio locale (`detail: [{ region, cell }]`) per M-58.
pub struct DetailZone {
    pub region: Sdf,
    pub target_cell: f64,
}

fn project_onto_zero_set(f: &Sdf, p: Vec3, base_cell: f64) -> Vec3 {
    let h = (base_cell * 0.02).clamp(1e-5, 0.05);
    let mut cur = [p.x, p.y, p.z];
    for _ in 0..3 {
        let d = f.eval(cur);
        if d.abs() <= 1e-6 {
            break;
        }
        let gx = (f.eval([cur[0] + h, cur[1], cur[2]]) - f.eval([cur[0] - h, cur[1], cur[2]]))
            / (2.0 * h);
        let gy = (f.eval([cur[0], cur[1] + h, cur[2]]) - f.eval([cur[0], cur[1] - h, cur[2]]))
            / (2.0 * h);
        let gz = (f.eval([cur[0], cur[1], cur[2] + h]) - f.eval([cur[0], cur[1], cur[2] - h]))
            / (2.0 * h);
        let g2 = gx * gx + gy * gy + gz * gz;
        if g2 < 1e-18 {
            break;
        }
        let step = (d / g2).clamp(-base_cell * 0.5, base_cell * 0.5);
        cur[0] -= step * gx;
        cur[1] -= step * gy;
        cur[2] -= step * gz;
    }
    Vec3::new(cur[0], cur[1], cur[2])
}

fn sdf_normal(f: &Sdf, p: Vec3, h: f64) -> Vec3 {
    let gx = f.eval([p.x + h, p.y, p.z]) - f.eval([p.x - h, p.y, p.z]);
    let gy = f.eval([p.x, p.y + h, p.z]) - f.eval([p.x, p.y - h, p.z]);
    let gz = f.eval([p.x, p.y, p.z + h]) - f.eval([p.x, p.y, p.z - h]);
    let len = (gx * gx + gy * gy + gz * gz).sqrt();
    if len > 1e-12 {
        Vec3::new(gx / len, gy / len, gz / len)
    } else {
        Vec3::new(0.0, 0.0, 1.0)
    }
}

/// Raffina i triangoli nelle zone `detail` o ad alta curvatura tramite Longest-Edge Bisection
/// water-tight (nessuna T-junction, preserva la manifoldness) e proietta i punti medi su `f = 0`.
fn refine_mesh_adaptive(
    f: &Sdf,
    verts: &mut Vec<Vec3>,
    tris: &mut Vec<[u32; 3]>,
    base_cell: f64,
    details: &[DetailZone],
    adaptive_curvature: bool,
) {
    if details.is_empty() && !adaptive_curvature {
        return;
    }
    let grad_h = (base_cell * 0.05).clamp(1e-4, 0.1);
    let max_passes = 4;
    for _pass in 0..max_passes {
        if tris.len() > MAX_REFINE_TRIS {
            emit_phase("mesh: raffinamento fermato (limite triangoli)");
            break;
        }
        emit_phase(&format!(
            "mesh: raffinamento {}/{} - {} triangoli",
            _pass + 1,
            max_passes,
            tris.len()
        ));
        if std::env::var_os("SLOTH_PROFILE").is_some() {
            eprintln!(
                "[refine] passata {} tris={} verts={}",
                _pass,
                tris.len(),
                verts.len()
            );
        }
        use rayon::prelude::*;
        let vnorm: Vec<Vec3> = if adaptive_curvature {
            verts
                .par_iter()
                .map(|&v| sdf_normal(f, v, grad_h))
                .collect()
        } else {
            Vec::new()
        };
        let mut needs_split: Vec<bool> = {
            let vref: &Vec<Vec3> = &*verts;
            let vn: &Vec<Vec3> = &vnorm;
            tris.par_iter()
                .map(|&[a, b, c]| {
                    let (va, vb, vc) = (vref[a as usize], vref[b as usize], vref[c as usize]);
                    let e0 = va.sub(vb).length();
                    let e1 = vb.sub(vc).length();
                    let e2 = vc.sub(va).length();
                    let max_e = e0.max(e1).max(e2);
                    let min_e = e0.min(e1).min(e2);
                    if max_e <= 0.05 || min_e <= 0.02 {
                        return false;
                    }
                    let centroid = Vec3::new(
                        (va.x + vb.x + vc.x) / 3.0,
                        (va.y + vb.y + vc.y) / 3.0,
                        (va.z + vb.z + vc.z) / 3.0,
                    );
                    let mut target_e = base_cell * 1.45;
                    for dz in details {
                        if dz.region.eval([va.x, va.y, va.z]) <= 0.0
                            || dz.region.eval([vb.x, vb.y, vb.z]) <= 0.0
                            || dz.region.eval([vc.x, vc.y, vc.z]) <= 0.0
                            || dz.region.eval([centroid.x, centroid.y, centroid.z]) <= 0.0
                        {
                            target_e = target_e.min(dz.target_cell * 1.45);
                        }
                    }
                    if adaptive_curvature && max_e > base_cell * 0.35 {
                        let na = vn[a as usize];
                        let nb = vn[b as usize];
                        let nc = vn[c as usize];
                        let min_dot = na.dot(nb).min(nb.dot(nc)).min(nc.dot(na));
                        if min_dot < 0.94 {
                            target_e = target_e.min(base_cell * 0.55);
                        }
                    }
                    max_e > target_e
                })
                .collect()
        };
        if !needs_split.iter().any(|&x| x) {
            break;
        }
        // Longest-edge bisection propagata per mantenere conformita' water-tight senza T-junction.
        let mut edge_to_tris: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for (ti, &[a, b, c]) in tris.iter().enumerate() {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                let key = if u < v { (u, v) } else { (v, u) };
                edge_to_tris.entry(key).or_default().push(ti);
            }
        }
        let mut marked_edges: HashMap<(u32, u32), u32> = HashMap::new();
        let mut marked_list: Vec<(u32, u32)> = Vec::new();
        let mut queue: Vec<usize> = (0..tris.len()).filter(|&i| needs_split[i]).collect();
        while let Some(ti) = queue.pop() {
            let [a, b, c] = tris[ti];
            let (va, vb, vc) = (verts[a as usize], verts[b as usize], verts[c as usize]);
            let d0 = va.sub(vb).length();
            let d1 = vb.sub(vc).length();
            let d2 = vc.sub(va).length();
            let (u, v) = if d0 >= d1 && d0 >= d2 {
                (a, b)
            } else if d1 >= d2 {
                (b, c)
            } else {
                (c, a)
            };
            let key = if u < v { (u, v) } else { (v, u) };
            if let std::collections::hash_map::Entry::Vacant(e) = marked_edges.entry(key) {
                e.insert(u32::MAX);
                marked_list.push(key);
                if let Some(adj) = edge_to_tris.get(&key) {
                    for &oti in adj {
                        if !needs_split[oti] {
                            needs_split[oti] = true;
                            queue.push(oti);
                        }
                    }
                }
            }
        }
        let new_pts: Vec<Vec3> = {
            let vref: &Vec<Vec3> = &*verts;
            marked_list
                .par_iter()
                .map(|&(u, v)| {
                    let pu = vref[u as usize];
                    let pv = vref[v as usize];
                    let edge_len = pu.sub(pv).length();
                    let mid = pu.add(pv).scale(0.5);
                    let nu = sdf_normal(f, pu, grad_h);
                    let nv = sdf_normal(f, pv, grad_h);
                    if nu.dot(nv) > 0.75 {
                        let cand = project_onto_zero_set(f, mid, base_cell);
                        if cand.sub(mid).length() <= edge_len * 0.25 {
                            cand
                        } else {
                            mid
                        }
                    } else {
                        mid
                    }
                })
                .collect()
        };
        for (key, pt) in marked_list.iter().zip(new_pts) {
            let idx = verts.len() as u32;
            verts.push(pt);
            marked_edges.insert(*key, idx);
        }
        let mut next_tris = Vec::with_capacity(tris.len() + marked_edges.len() * 2);
        for &[a, b, c] in tris.iter() {
            let k0 = if a < b { (a, b) } else { (b, a) };
            let k1 = if b < c { (b, c) } else { (c, b) };
            let k2 = if c < a { (c, a) } else { (a, c) };
            let m0 = marked_edges.get(&k0).copied();
            let m1 = marked_edges.get(&k1).copied();
            let m2 = marked_edges.get(&k2).copied();
            match (m0, m1, m2) {
                (None, None, None) => next_tris.push([a, b, c]),
                (Some(m), None, None) => {
                    next_tris.push([a, m, c]);
                    next_tris.push([m, b, c]);
                }
                (None, Some(m), None) => {
                    next_tris.push([b, m, a]);
                    next_tris.push([m, c, a]);
                }
                (None, None, Some(m)) => {
                    next_tris.push([c, m, b]);
                    next_tris.push([m, a, b]);
                }
                (Some(mab), Some(mbc), None) => {
                    next_tris.push([a, mab, mbc]);
                    next_tris.push([a, mbc, c]);
                    next_tris.push([mab, b, mbc]);
                }
                (None, Some(mbc), Some(mca)) => {
                    next_tris.push([b, mbc, mca]);
                    next_tris.push([b, mca, a]);
                    next_tris.push([mbc, c, mca]);
                }
                (Some(mab), None, Some(mca)) => {
                    next_tris.push([c, mca, mab]);
                    next_tris.push([c, mab, b]);
                    next_tris.push([mca, a, mab]);
                }
                (Some(mab), Some(mbc), Some(mca)) => {
                    next_tris.push([a, mab, mca]);
                    next_tris.push([mab, b, mbc]);
                    next_tris.push([mca, mbc, c]);
                    next_tris.push([mab, mbc, mca]);
                }
            }
        }
        *tris = next_tris;
    }
}

pub fn realize_field_solid_counted_with(
    arena: &IrArena,
    id: NodeId,
    max_cells: usize,
    solids: &mut dyn FnMut(NodeId) -> Result<Arc<Mesh>, KernelError>,
) -> Result<(Mesh, usize), KernelError> {
    let IrOp::FToSolid {
        field,
        cell,
        detail,
        adaptive_curvature,
    } = &arena.get(id).op
    else {
        return Err(KernelError::InvalidDimensions("node is not field_to_solid"));
    };
    let cell = *cell;
    let adaptive_curvature = *adaptive_curvature;
    if !(cell.is_finite() && cell > 0.0) {
        return Err(KernelError::InvalidDimensions(
            "field cell must be finite and > 0",
        ));
    }
    let mut cache: HashMap<sloth_ir::IrHash, Sdf> = HashMap::new();
    let sdf = Sdf::from_ir_cached(arena, *field, solids, &mut cache)?;
    let mut detail_zones = Vec::with_capacity(detail.len());
    for (reg_id, target_cell) in detail {
        let reg_sdf = Sdf::from_ir_cached(arena, *reg_id, solids, &mut cache)?;
        detail_zones.push(DetailZone {
            region: reg_sdf,
            target_cell: *target_cell,
        });
    }
    let (lo, hi) = field_extent(arena, *field)?;
    let g = GridSpec {
        min: std::array::from_fn(|i| (lo[i] / cell).floor() * cell - cell),
        max: std::array::from_fn(|i| (hi[i] / cell).ceil() * cell + cell),
        cell,
        max_cells,
    };
    let mesh = field_to_mesh_adaptive(&sdf, &g, &detail_zones, adaptive_curvature)?;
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

/// Profondita' massima della spezzatura dei triangoli di confine fra regioni (M-52d).
const REGION_SPLIT_MAX_DEPTH: u32 = 5;

/// Assegna la regione a un triangolo; se i vertici e il baricentro cadono in regioni diverse lo
/// spezza a stella (1 -> 3 attorno al baricentro: stessa superficie, stesso orientamento,
/// nessuna T-giunzione) fino alla tolleranza geometrica `min_area2` o a `REGION_SPLIT_MAX_DEPTH`.
#[allow(clippy::too_many_arguments)]
fn split_by_region(
    f: &Sdf,
    verts: &mut Vec<Vec3>,
    vr: &mut Vec<u32>,
    t: [u32; 3],
    depth: u32,
    min_area2: f64,
    tris: &mut Vec<[u32; 3]>,
    regs: &mut Vec<u32>,
) {
    let (a, b, c) = (
        verts[t[0] as usize],
        verts[t[1] as usize],
        verts[t[2] as usize],
    );
    let m = [
        (a.x + b.x + c.x) / 3.0,
        (a.y + b.y + c.y) / 3.0,
        (a.z + b.z + c.z) / 3.0,
    ];
    let rm = f.region_at(m);
    let uniform = vr[t[0] as usize] == rm && vr[t[1] as usize] == rm && vr[t[2] as usize] == rm;
    let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
    let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
    let cx = ab[1] * ac[2] - ab[2] * ac[1];
    let cy = ab[2] * ac[0] - ab[0] * ac[2];
    let cz = ab[0] * ac[1] - ab[1] * ac[0];
    let area2 = (cx * cx + cy * cy + cz * cz).sqrt();
    if depth >= REGION_SPLIT_MAX_DEPTH || uniform || (depth >= 2 && area2 <= min_area2) {
        tris.push(t);
        regs.push(rm);
        return;
    }
    let mi = verts.len() as u32;
    verts.push(Vec3::new(m[0], m[1], m[2]));
    vr.push(rm);
    for child in [[t[0], t[1], mi], [t[1], t[2], mi], [t[2], t[0], mi]] {
        split_by_region(f, verts, vr, child, depth + 1, min_area2, tris, regs);
    }
}

/// Estrae la superficie `campo = 0` come mesh chiusa con normali uscenti.
pub fn field_to_mesh(f: &Sdf, g: &GridSpec) -> Result<Mesh, KernelError> {
    field_to_mesh_adaptive(f, g, &[], false)
}

pub fn field_to_mesh_adaptive(
    f: &Sdf,
    g: &GridSpec,
    details: &[DetailZone],
    adaptive_curvature: bool,
) -> Result<Mesh, KernelError> {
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
    let prof = std::env::var_os("SLOTH_PROFILE").is_some();
    emit_phase(&format!("mesh: valutazione campo ({} punti)", vals.len()));
    let t_grid = std::time::Instant::now();
    {
        use rayon::prelude::*;
        let (n1, n2) = (n[1], n[2]);
        let (gmin, gcell) = (g.min, g.cell);
        vals.par_chunks_mut(sx).enumerate().for_each(|(i, slab)| {
            for j in 0..=n1 {
                for k in 0..=n2 {
                    let p = [
                        gmin[0] + i as f64 * gcell,
                        gmin[1] + j as f64 * gcell,
                        gmin[2] + k as f64 * gcell,
                    ];
                    slab[j * sy + k] = f.eval(p);
                }
            }
        });
    }
    if prof {
        eprintln!(
            "[mesh] grid {}x{}x{} = {} punti in {:.2}s",
            n[0] + 1,
            n[1] + 1,
            n[2] + 1,
            vals.len(),
            t_grid.elapsed().as_secs_f64()
        );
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

    refine_mesh_adaptive(
        f,
        &mut b.vertices,
        &mut b.triangles,
        g.cell,
        details,
        adaptive_curvature,
    );

    if prof {
        eprintln!(
            "[mesh] dopo refine: tris={} verts={} (t={:.2}s dall'inizio griglia)",
            b.triangles.len(),
            b.vertices.len(),
            t_grid.elapsed().as_secs_f64()
        );
    }
    emit_phase(&format!(
        "mesh: colori e controllo manifold ({} triangoli)",
        b.triangles.len()
    ));
    let mut mesh;
    if f.has_paint() {
        if f.contains_continuous_paint() {
            let regions: Vec<u32> = b
                .triangles
                .iter()
                .map(|t| {
                    let (va, vb, vc) = (
                        b.vertices[t[0] as usize],
                        b.vertices[t[1] as usize],
                        b.vertices[t[2] as usize],
                    );
                    f.region_at([
                        (va.x + vb.x + vc.x) / 3.0,
                        (va.y + vb.y + vc.y) / 3.0,
                        (va.z + vb.z + vc.z) / 3.0,
                    ])
                })
                .collect();
            mesh = Mesh::new(b.vertices, b.triangles);
            mesh.regions = regions;
        } else {
            let mut verts = b.vertices;
            let mut vr: Vec<u32> = verts.iter().map(|v| f.region_at([v.x, v.y, v.z])).collect();
            let mut tris = Vec::with_capacity(b.triangles.len());
            let mut regions = Vec::with_capacity(b.triangles.len());
            let min_area2 = (g.cell * 0.25).powi(2);
            for t in b.triangles {
                split_by_region(
                    f,
                    &mut verts,
                    &mut vr,
                    t,
                    0,
                    min_area2,
                    &mut tris,
                    &mut regions,
                );
            }
            mesh = Mesh::new(verts, tris);
            mesh.regions = regions;
        }
    } else {
        mesh = Mesh::new(b.vertices, b.triangles);
    }
    if prof {
        region_hist("field_to_solid", &mesh);
    }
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
    /// `cargo test -p sloth-kernel --release field:: -- --ignored --nocapture`
    #[test]
    #[ignore = "report manuale informativo: eseguire con --release -- --ignored --nocapture"]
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
    /// `cargo test -p sloth-kernel --release field:: -- --ignored --nocapture`
    #[test]
    #[ignore = "misura dei tempi su griglia 200^3: lento, eseguire in release"]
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

    /// `cargo test -p sloth-kernel tpms_gradient_report -- --nocapture`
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
            union_both: false,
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

#[cfg(test)]
mod paint_tests {
    use super::*;

    const RED: u32 = 0xFF00_00FF;
    const BLUE: u32 = 0x0000_FFFF;

    fn blob(by: [f64; 3], rgba: Option<u32>) -> Sdf {
        let s = Sdf::Translate {
            child: Box::new(Sdf::Sphere { r: 3.0 }),
            by,
        };
        match rgba {
            Some(c) => Sdf::Paint {
                child: Box::new(s),
                rgba: c,
            },
            None => s,
        }
    }

    fn two(a: Option<u32>, b: Option<u32>) -> Sdf {
        Sdf::SmoothUnion {
            a: Box::new(blob([-2.0, 0.0, 0.0], a)),
            b: Box::new(blob([2.0, 0.0, 0.0], b)),
            k: 2.0,
        }
    }

    fn grid() -> GridSpec {
        GridSpec {
            min: [-8.0; 3],
            max: [8.0; 3],
            cell: 0.5,
            max_cells: 10_000_000,
        }
    }

    fn area_by_region(m: &Mesh) -> std::collections::BTreeMap<u32, f64> {
        let mut out = std::collections::BTreeMap::new();
        for (i, t) in m.triangles.iter().enumerate() {
            let (a, b, c) = (
                m.vertices[t[0] as usize],
                m.vertices[t[1] as usize],
                m.vertices[t[2] as usize],
            );
            let u = [b.x - a.x, b.y - a.y, b.z - a.z];
            let v = [c.x - a.x, c.y - a.y, c.z - a.z];
            let cr = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let ar = 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
            *out.entry(m.regions[i]).or_insert(0.0) += ar;
        }
        out
    }

    #[test]
    fn unpainted_field_has_no_regions_and_same_geometry() {
        let plain = field_to_mesh(&two(None, None), &grid()).expect("mesh");
        assert!(plain.regions.is_empty());
        let painted = field_to_mesh(&two(Some(RED), Some(RED)), &grid()).expect("mesh");
        assert_eq!(plain.vertices, painted.vertices);
        assert_eq!(plain.triangles, painted.triangles);
    }

    #[test]
    fn two_colors_both_appear_after_canonicalize() {
        let mut m = field_to_mesh(&two(Some(RED), Some(BLUE)), &grid()).expect("mesh");
        assert_eq!(m.regions.len(), m.triangles.len());
        let before = area_by_region(&m);
        assert!(before.get(&RED).copied().unwrap_or(0.0) > 10.0);
        assert!(before.get(&BLUE).copied().unwrap_or(0.0) > 10.0);
        m.canonicalize();
        assert!(m.check_manifold().is_valid_solid());
        assert_eq!(m.regions.len(), m.triangles.len());
        let after = area_by_region(&m);
        assert!(after.get(&RED).copied().unwrap_or(0.0) > 10.0, "{after:?}");
        assert!(after.get(&BLUE).copied().unwrap_or(0.0) > 10.0, "{after:?}");
        let zero = after.get(&0).copied().unwrap_or(0.0);
        let total: f64 = after.values().sum();
        assert!(
            zero < 0.02 * total,
            "troppi triangoli senza colore: {zero} su {total}"
        );
    }

    #[test]
    fn colors_split_where_the_blobs_meet_and_are_symmetric() {
        let m = field_to_mesh(&two(Some(RED), Some(BLUE)), &grid()).expect("mesh");
        let ar = area_by_region(&m);
        let (r, b) = (ar[&RED], ar[&BLUE]);
        assert!((r - b).abs() < 0.05 * (r + b), "{r} vs {b}");
    }

    #[test]
    fn meshing_with_colors_is_deterministic() {
        let a = field_to_mesh(&two(Some(RED), Some(BLUE)), &grid()).expect("a");
        let b = field_to_mesh(&two(Some(RED), Some(BLUE)), &grid()).expect("b");
        assert_eq!(a.regions, b.regions);
        assert_eq!(a.triangles, b.triangles);
    }

    #[test]
    fn subtraction_cut_face_takes_the_tool_color() {
        let f = Sdf::Bool {
            a: Box::new(Sdf::Paint {
                child: Box::new(Sdf::Sphere { r: 4.0 }),
                rgba: RED,
            }),
            b: Box::new(Sdf::Paint {
                child: Box::new(blob([4.0, 0.0, 0.0], None)),
                rgba: BLUE,
            }),
            op: 1,
        };
        let m = field_to_mesh(&f, &grid()).expect("mesh");
        let ar = area_by_region(&m);
        assert!(ar.get(&RED).copied().unwrap_or(0.0) > 10.0);
        assert!(ar.get(&BLUE).copied().unwrap_or(0.0) > 5.0, "{ar:?}");
    }
}

#[cfg(test)]
mod paint_where_tests {
    use super::*;

    const RED: u32 = 0xFF00_00FF;
    const BLUE: u32 = 0x0000_FFFF;

    fn head(decal: bool, at: [f64; 3]) -> Sdf {
        let base = Sdf::Paint {
            child: Box::new(Sdf::Sphere { r: 5.0 }),
            rgba: RED,
        };
        if !decal {
            return base;
        }
        Sdf::PaintWhere {
            child: Box::new(base),
            mask: Box::new(Sdf::Translate {
                child: Box::new(Sdf::Sphere { r: 2.0 }),
                by: at,
            }),
            rgba: BLUE,
        }
    }

    fn grid() -> GridSpec {
        GridSpec {
            min: [-8.0; 3],
            max: [8.0; 3],
            cell: 0.5,
            max_cells: 10_000_000,
        }
    }

    fn areas(m: &Mesh) -> (f64, f64) {
        let (mut red, mut blue) = (0.0, 0.0);
        for (i, t) in m.triangles.iter().enumerate() {
            let (a, b, c) = (
                m.vertices[t[0] as usize],
                m.vertices[t[1] as usize],
                m.vertices[t[2] as usize],
            );
            let u = [b.x - a.x, b.y - a.y, b.z - a.z];
            let v = [c.x - a.x, c.y - a.y, c.z - a.z];
            let cr = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let ar = 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
            if m.regions[i] == BLUE {
                blue += ar;
            } else if m.regions[i] == RED {
                red += ar;
            }
        }
        (red, blue)
    }

    #[test]
    fn decal_does_not_change_geometry() {
        let a = field_to_mesh(&head(false, [0.0; 3]), &grid()).expect("a");
        let b = field_to_mesh(&head(true, [0.0, -5.0, 0.0]), &grid()).expect("b");
        // M-52d: i triangoli di confine sono spezzati, la superficie resta la stessa.
        let (aa, ab) = (surface_area(&a), surface_area(&b));
        assert!((aa - ab).abs() < 1e-9 * aa, "{aa} vs {ab}");
        assert!(b.triangles.len() > a.triangles.len());
    }

    #[test]
    fn uniform_paint_does_not_split_triangles() {
        let a = field_to_mesh(&head(false, [0.0; 3]), &grid()).expect("a");
        let plain = field_to_mesh(&Sdf::Sphere { r: 5.0 }, &grid()).expect("plain");
        assert_eq!(a.vertices, plain.vertices);
        assert_eq!(a.triangles, plain.triangles);
    }

    fn surface_area(m: &Mesh) -> f64 {
        let mut s = 0.0;
        for t in &m.triangles {
            let (a, b, c) = (
                m.vertices[t[0] as usize],
                m.vertices[t[1] as usize],
                m.vertices[t[2] as usize],
            );
            let u = [b.x - a.x, b.y - a.y, b.z - a.z];
            let v = [c.x - a.x, c.y - a.y, c.z - a.z];
            let cr = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            s += 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
        }
        s
    }

    #[test]
    fn decal_colors_a_small_patch_only() {
        let m = field_to_mesh(&head(true, [0.0, -5.0, 0.0]), &grid()).expect("mesh");
        let (red, blue) = areas(&m);
        assert!(blue > 5.0 && blue < 25.0, "blue = {blue}");
        assert!(red > 250.0, "red = {red}");
    }

    #[test]
    fn decal_far_from_the_surface_colors_nothing() {
        let m = field_to_mesh(&head(true, [0.0, 0.0, 0.0]), &grid()).expect("mesh");
        let (_, blue) = areas(&m);
        assert!(blue == 0.0, "blue = {blue}");
    }

    #[test]
    fn decal_meshing_is_deterministic() {
        let a = field_to_mesh(&head(true, [0.0, -5.0, 0.0]), &grid()).expect("a");
        let b = field_to_mesh(&head(true, [0.0, -5.0, 0.0]), &grid()).expect("b");
        assert_eq!(a.regions, b.regions);
    }
}

#[cfg(test)]
mod cone_tests {
    use super::*;

    fn cone() -> Sdf {
        Sdf::Prim {
            kind: 5,
            axis: 0,
            k: [10.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0],
        }
    }

    fn grid() -> GridSpec {
        GridSpec {
            min: [-6.0, -6.0, -6.0],
            max: [6.0, 6.0, 14.0],
            cell: 0.25,
            max_cells: 10_000_000,
        }
    }

    fn cap(r: f64, h: f64) -> f64 {
        std::f64::consts::PI * h * h * (3.0 * r - h) / 3.0
    }

    #[test]
    fn distance_is_exact_on_the_axis_ends() {
        let c = cone();
        assert!((c.eval([0.0, 0.0, -4.0])).abs() < 1e-12);
        assert!((c.eval([0.0, 0.0, 12.0])).abs() < 1e-12);
        assert!(c.eval([0.0, 0.0, 5.0]) < 0.0);
        assert!(c.eval([10.0, 0.0, 5.0]) > 0.0);
    }

    #[test]
    fn volume_matches_the_analytic_formula() {
        let m = field_to_mesh(&cone(), &grid()).expect("mesh");
        assert!(m.check_manifold().is_valid_solid());
        let mut vol = 0.0;
        for t in &m.triangles {
            let (a, b, c) = (
                m.vertices[t[0] as usize],
                m.vertices[t[1] as usize],
                m.vertices[t[2] as usize],
            );
            vol += (a.x * (b.y * c.z - b.z * c.y) - a.y * (b.x * c.z - b.z * c.x)
                + a.z * (b.x * c.y - b.y * c.x))
                / 6.0;
        }
        let (h, r1, r2) = (10.0_f64, 4.0_f64, 2.0_f64);
        let s = (r1 - r2) / h;
        let c = (1.0 - s * s).sqrt();
        let (rr1, rr2) = (r1 * c, r2 * c);
        let hh = h * c * c;
        let frustum = std::f64::consts::PI * hh / 3.0 * (rr1 * rr1 + rr1 * rr2 + rr2 * rr2);
        let sphere1 = 4.0 / 3.0 * std::f64::consts::PI * r1.powi(3) - cap(r1, r1 * (1.0 - s));
        let sphere2 = cap(r2, r2 * (1.0 - s));
        let want = frustum + sphere1 + sphere2;
        assert!((vol - want).abs() < 0.03 * want, "{vol} vs {want}");
    }

    #[test]
    fn extent_covers_both_spheres() {
        let (lo, hi) = prim_extent(5, 0, &[10.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0]).unwrap();
        assert_eq!(lo, [-4.0, -4.0, -4.0]);
        assert_eq!(hi, [4.0, 4.0, 12.0]);
    }
}

#[cfg(test)]
mod ffd_skin_tests {
    use super::*;

    #[test]
    fn ffd_translates_and_deforms_deterministically() {
        let offsets = vec![[2.0, 0.0, 0.0]; 8];
        let f = Sdf::Ffd {
            child: Box::new(Sdf::Sphere { r: 3.0 }),
            min: [-4.0, -4.0, -4.0],
            max: [4.0, 4.0, 4.0],
            n: [2, 2, 2],
            offsets: Arc::new(offsets),
        };
        assert!(f.eval([2.0, 0.0, 0.0]) < 0.0);
        assert!(f.eval([-2.5, 0.0, 0.0]) > 0.0);
        let g = GridSpec {
            min: [-6.0, -6.0, -6.0],
            max: [8.0, 6.0, 6.0],
            cell: 0.4,
            max_cells: 1_000_000,
        };
        let m1 = field_to_mesh(&f, &g).expect("mesh");
        let m2 = field_to_mesh(&f, &g).expect("mesh");
        assert!(m1.check_manifold().is_valid_solid());
        assert_eq!(m1, m2);
    }

    #[test]
    fn skin_moves_field_with_bone_transform() {
        let m = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 3.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let f = Sdf::Skin {
            child: Box::new(Sdf::Sphere { r: 3.0 }),
            bones: Arc::new(vec![SkinBone {
                a: [0.0, 0.0, -2.0],
                b: [0.0, 0.0, 2.0],
                m,
            }]),
            falloff: 5.0,
        };
        assert!(f.eval([0.0, 3.0, 0.0]) < 0.0);
        assert!(f.eval([0.0, -1.5, 0.0]) > 0.0);
    }
}

/// Profondita' massima di annidamento dei nodi campo (protegge `Sdf::eval` e il drop ricorsivi).
const MAX_FIELD_DEPTH: u32 = 4096;

thread_local! {
    static FIELD_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Oltre questo numero di triangoli il raffinamento adattivo si ferma (protezione memoria/tempo).
const MAX_REFINE_TRIS: usize = 3_000_000;

/// Annuncia la fase corrente al processo padre (animazione di `sloth build`); no-op altrove.
pub fn emit_phase(text: &str) {
    use std::io::Write;
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("SLOTH_UI_CHILD").is_some()) {
        let mut e = std::io::stderr().lock();
        let _ = e.write_all(format!("\u{1}P:{text}\n").as_bytes());
    }
}

/// Con `SLOTH_PROFILE` stampa i triangoli per colore (0xRRGGBBAA) di una mesh (diagnostica).
pub fn region_hist(label: &str, m: &Mesh) {
    if std::env::var_os("SLOTH_PROFILE").is_none() {
        return;
    }
    let mut h: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
    for i in 0..m.triangles.len() {
        *h.entry(m.region_of(i)).or_default() += 1;
    }
    let s: Vec<String> = h.iter().map(|(k, v)| format!("{k:08x}={v}")).collect();
    eprintln!(
        "[regioni] {label}: {} tri; {}",
        m.triangles.len(),
        s.join(" ")
    );
}
