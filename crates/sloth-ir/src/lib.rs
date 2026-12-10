// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! IR geometrica e hash-consing BLAKE3 per Sloth (M-06).

pub mod hash;
pub mod node;

pub use hash::{IrHash, IrHasher, canonical_f64_bits};
pub use node::{BoneData, IrNode, IrOp, Mat4, NodeId};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArenaStats {
    pub total_requests: u64,
    pub dedup_hits: u64,
    pub unique_nodes: usize,
}

/// Arena hash-consed per il DAG geometrico CSG.
/// Garantisce che ogni sotto-albero geometricamente identico condivida un unico `NodeId` e `IrHash`.
#[derive(Debug, Clone, Default)]
pub struct IrArena {
    nodes: Vec<IrNode>,
    by_hash: HashMap<IrHash, NodeId>,
    total_requests: u64,
    dedup_hits: u64,
}

impl IrArena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, id: NodeId) -> &IrNode {
        &self.nodes[id.0 as usize]
    }

    pub fn hash_of(&self, id: NodeId) -> IrHash {
        self.nodes[id.0 as usize].hash
    }

    pub fn nodes(&self) -> &[IrNode] {
        &self.nodes
    }

    pub fn stats(&self) -> ArenaStats {
        ArenaStats {
            total_requests: self.total_requests,
            dedup_hits: self.dedup_hits,
            unique_nodes: self.nodes.len(),
        }
    }

    /// Inserisce un'operazione nell'arena applicando canonicalizzazione, appiattimento associativo
    /// e deduplicazione BLAKE3.
    pub fn intern(&mut self, op: IrOp) -> NodeId {
        self.total_requests += 1;

        let op = match op {
            IrOp::Union(children) => {
                // Appiattimento associativo: Union([Union(A, B), C]) -> Union([A, B, C])
                let mut flat = Vec::with_capacity(children.len());
                for id in children {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Union(inner) => flat.extend_from_slice(inner),
                        _ => flat.push(id),
                    }
                }
                flat.sort_by_key(|&id| self.hash_of(id));
                flat.dedup();
                if flat.len() == 1 {
                    self.dedup_hits += 1;
                    return flat[0];
                }
                IrOp::Union(flat)
            }
            IrOp::Intersection(children) => {
                // Appiattimento associativo: Intersection([Intersection(A, B), C]) -> Intersection([A, B, C])
                let mut flat = Vec::with_capacity(children.len());
                for id in children {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Intersection(inner) => flat.extend_from_slice(inner),
                        _ => flat.push(id),
                    }
                }
                flat.sort_by_key(|&id| self.hash_of(id));
                flat.dedup();
                if flat.len() == 1 {
                    self.dedup_hits += 1;
                    return flat[0];
                }
                IrOp::Intersection(flat)
            }
            IrOp::Hull(mut children) => {
                children.sort_by_key(|&id| self.hash_of(id));
                children.dedup();
                if children.len() == 1 {
                    self.dedup_hits += 1;
                    return children[0];
                }
                IrOp::Hull(children)
            }
            IrOp::Difference { base, subtract } => {
                // Appiattimento associativo: (base - S1) - S2 -> base - (S1 U S2)
                let (real_base, mut flat_sub) = match &self.nodes[base.0 as usize].op {
                    IrOp::Difference {
                        base: inner_base,
                        subtract: inner_sub,
                    } => {
                        let mut v = Vec::with_capacity(inner_sub.len() + subtract.len());
                        v.extend_from_slice(inner_sub);
                        (*inner_base, v)
                    }
                    _ => (base, Vec::with_capacity(subtract.len())),
                };
                for id in subtract {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Union(inner) => flat_sub.extend_from_slice(inner),
                        _ => flat_sub.push(id),
                    }
                }
                flat_sub.sort_by_key(|&id| self.hash_of(id));
                flat_sub.dedup();
                if flat_sub.is_empty() {
                    self.dedup_hits += 1;
                    return real_base;
                }
                IrOp::Difference {
                    base: real_base,
                    subtract: flat_sub,
                }
            }
            IrOp::Transform { child, matrix } => {
                if matrix == Mat4::IDENTITY {
                    self.dedup_hits += 1;
                    return child;
                }
                // Composizione affine: Transform(Transform(c, M1), M2) -> Transform(c, M2 * M1)
                if let IrOp::Transform {
                    child: inner_child,
                    matrix: inner_mat,
                } = self.nodes[child.0 as usize].op
                {
                    let combined = matrix.mul(&inner_mat);
                    if combined == Mat4::IDENTITY {
                        self.dedup_hits += 1;
                        return inner_child;
                    }
                    IrOp::Transform {
                        child: inner_child,
                        matrix: combined,
                    }
                } else {
                    IrOp::Transform { child, matrix }
                }
            }
            IrOp::Union2(children) => {
                let mut flat = Vec::with_capacity(children.len());
                for id in children {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Union2(inner) => flat.extend_from_slice(inner),
                        _ => flat.push(id),
                    }
                }
                flat.sort_by_key(|&id| self.hash_of(id));
                flat.dedup();
                if flat.len() == 1 {
                    self.dedup_hits += 1;
                    return flat[0];
                }
                IrOp::Union2(flat)
            }
            IrOp::Intersection2(children) => {
                let mut flat = Vec::with_capacity(children.len());
                for id in children {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Intersection2(inner) => flat.extend_from_slice(inner),
                        _ => flat.push(id),
                    }
                }
                flat.sort_by_key(|&id| self.hash_of(id));
                flat.dedup();
                if flat.len() == 1 {
                    self.dedup_hits += 1;
                    return flat[0];
                }
                IrOp::Intersection2(flat)
            }
            IrOp::Difference2 { base, subtract } => {
                let (real_base, mut flat_sub) = match &self.nodes[base.0 as usize].op {
                    IrOp::Difference2 {
                        base: inner_base,
                        subtract: inner_sub,
                    } => (*inner_base, inner_sub.clone()),
                    _ => (base, Vec::with_capacity(subtract.len())),
                };
                for id in subtract {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Union2(inner) => flat_sub.extend_from_slice(inner),
                        _ => flat_sub.push(id),
                    }
                }
                flat_sub.sort_by_key(|&id| self.hash_of(id));
                flat_sub.dedup();
                if flat_sub.is_empty() {
                    self.dedup_hits += 1;
                    return real_base;
                }
                IrOp::Difference2 {
                    base: real_base,
                    subtract: flat_sub,
                }
            }
            other => other,
        };

        let hash = op.compute_hash(|id| self.hash_of(id));
        if let Some(&existing) = self.by_hash.get(&hash) {
            self.dedup_hits += 1;
            return existing;
        }

        let id = NodeId(self.nodes.len() as u32);
        self.nodes.push(IrNode { id, hash, op });
        self.by_hash.insert(hash, id);
        id
    }

    // --- Helper ergonomici per l'Evaluator (M-08) ---

    pub fn shape2(&mut self, r: sloth_geom2::Region) -> NodeId {
        self.intern(IrOp::Shape2(r))
    }

    pub fn union2(&mut self, c: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Union2(c))
    }

    pub fn intersection2(&mut self, c: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Intersection2(c))
    }

    pub fn difference2(&mut self, base: NodeId, subtract: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Difference2 { base, subtract })
    }

    pub fn box3(&mut self, x: f64, y: f64, z: f64, center: bool) -> NodeId {
        self.intern(IrOp::Box { x, y, z, center })
    }

    pub fn cylinder(
        &mut self,
        r_bottom: f64,
        r_top: f64,
        h: f64,
        segments: u32,
        center: bool,
    ) -> NodeId {
        self.intern(IrOp::Cylinder {
            r_bottom,
            r_top,
            h,
            segments,
            center,
        })
    }

    pub fn sphere(&mut self, r: f64, segments: u32) -> NodeId {
        self.intern(IrOp::Sphere { r, segments })
    }

    /// Campo sfera. Rifiuta raggi non finiti o non positivi.
    pub fn field_sphere(&mut self, r: f64) -> Result<NodeId, &'static str> {
        if !r.is_finite() || r <= 0.0 {
            return Err("field sphere radius must be finite and > 0");
        }
        Ok(self.intern(IrOp::FSphere { r }))
    }

    /// Primitiva di campo (M-48a). `kind`: 0 box (p = x, y, z, round), 1 cilindro (p = r, h),
    /// 2 toro (p = maggiore, minore), 3 capsula (p = a, b, r), 4 piano (p = normale, offset).
    /// `axis` 0..2 per cilindro e toro. Rifiuta valori non finiti o dimensioni non positive;
    /// la normale del piano viene normalizzata, `-0.0` diventa `0.0` (hash stabile).
    pub fn field_prim(&mut self, kind: u8, axis: u8, p: [f64; 7]) -> Result<NodeId, &'static str> {
        if p.iter().any(|v| !v.is_finite()) {
            return Err("field primitive parameters must be finite");
        }
        if axis > 2 {
            return Err("field primitive axis must be x, y or z");
        }
        let p = p.map(|v| v + 0.0);
        let mut q = [0.0_f64; 7];
        let mut axis_used = 0;
        match kind {
            0 => {
                if p[0] <= 0.0 || p[1] <= 0.0 || p[2] <= 0.0 {
                    return Err("field box size must be > 0");
                }
                if p[3] < 0.0 || p[3] > 0.5 * p[0].min(p[1]).min(p[2]) {
                    return Err("field box round must be between 0 and half the smallest side");
                }
                q[..4].copy_from_slice(&p[..4]);
            }
            1 => {
                if p[0] <= 0.0 || p[1] <= 0.0 {
                    return Err("field cylinder radius and height must be > 0");
                }
                q[..2].copy_from_slice(&p[..2]);
                axis_used = axis;
            }
            2 => {
                if p[0] <= 0.0 || p[1] <= 0.0 || p[1] >= p[0] {
                    return Err("field torus needs 0 < minor < major");
                }
                q[..2].copy_from_slice(&p[..2]);
                axis_used = axis;
            }
            3 => {
                if p[6] <= 0.0 {
                    return Err("field capsule radius must be > 0");
                }
                q = p;
            }
            4 => {
                let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                if len <= 0.0 {
                    return Err("field plane normal must be non-zero");
                }
                q[0] = p[0] / len + 0.0;
                q[1] = p[1] / len + 0.0;
                q[2] = p[2] / len + 0.0;
                q[3] = p[3];
            }
            5 => {
                if p[0] <= 0.0 || p[1] <= 0.0 || p[2] <= 0.0 {
                    return Err("field cone height and radii must be > 0");
                }
                if p[0] <= (p[1] - p[2]).abs() {
                    return Err(
                        "field cone: one sphere contains the other (height must exceed the radius difference)",
                    );
                }
                q[..3].copy_from_slice(&p[..3]);
            }
            _ => return Err("unknown field primitive"),
        }
        Ok(self.intern(IrOp::FPrim {
            kind,
            axis: axis_used,
            p: q,
        }))
    }

    /// Campo di rumore (M-48d). `kind` 0: valore (`a` = ampiezza > 0, `b` = bias),
    /// 1: Worley (`a` = raggio > 0, `b` ignorato). `scale` > 0, `seed` obbligatorio.
    pub fn field_noise(
        &mut self,
        kind: u8,
        scale: f64,
        seed: i64,
        a: f64,
        b: f64,
    ) -> Result<NodeId, &'static str> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err("noise scale must be finite and > 0");
        }
        if !a.is_finite() || !b.is_finite() {
            return Err("noise parameters must be finite");
        }
        if a <= 0.0 {
            return Err("noise amplitude or worley radius must be > 0");
        }
        if kind > 1 {
            return Err("unknown noise kind");
        }
        let b = if kind == 1 { 0.0 } else { b + 0.0 };
        Ok(self.intern(IrOp::FNoise {
            kind,
            scale,
            seed,
            a: a + 0.0,
            b,
        }))
    }

    /// Campo traslato. Rifiuta NaN/infiniti; `-0.0` e' normalizzato a `0.0` (hash stabile).
    pub fn field_translate(
        &mut self,
        child: NodeId,
        offset: [f64; 3],
    ) -> Result<NodeId, &'static str> {
        if offset.iter().any(|o| !o.is_finite()) {
            return Err("field translation must be finite");
        }
        let offset = [offset[0] + 0.0, offset[1] + 0.0, offset[2] + 0.0];
        Ok(self.intern(IrOp::FTranslate { child, offset }))
    }

    /// Campo ruotato (M-51): `angles` in rad attorno a x, y, z (Rz*Ry*Rx). `-0.0` e' normalizzato.
    pub fn field_rotate(
        &mut self,
        child: NodeId,
        angles: [f64; 3],
    ) -> Result<NodeId, &'static str> {
        if angles.iter().any(|a| !a.is_finite()) {
            return Err("field rotation must be finite");
        }
        let angles = [angles[0] + 0.0, angles[1] + 0.0, angles[2] + 0.0];
        Ok(self.intern(IrOp::FRotate { child, angles }))
    }

    /// Campo scalato (M-51): fattori finiti e > 0.
    pub fn field_scale(
        &mut self,
        child: NodeId,
        factors: [f64; 3],
    ) -> Result<NodeId, &'static str> {
        if factors.iter().any(|f| !(f.is_finite() && *f > 0.0)) {
            return Err("field scale factors must be finite and > 0");
        }
        Ok(self.intern(IrOp::FScale { child, factors }))
    }

    /// Unione liscia di due campi. Rifiuta `k` non finito o non positivo.
    pub fn field_smooth_union(
        &mut self,
        a: NodeId,
        b: NodeId,
        k: f64,
    ) -> Result<NodeId, &'static str> {
        if !k.is_finite() || k <= 0.0 {
            return Err("smooth union radius must be finite and > 0");
        }
        Ok(self.intern(IrOp::FSmoothUnion { a, b, k }))
    }

    /// Campo di distanza con segno di un solido. Rifiuta campi, regioni 2D e percorsi.
    pub fn field_from_solid(&mut self, solid: NodeId) -> Result<NodeId, &'static str> {
        if self.is_derived_field(solid) {
            return Err("field_from_solid expects a solid");
        }
        if matches!(
            self.get(solid).op,
            IrOp::FSphere { .. }
                | IrOp::FPrim { .. }
                | IrOp::FNoise { .. }
                | IrOp::FTranslate { .. }
                | IrOp::FSmoothUnion { .. }
                | IrOp::FFromSolid { .. }
                | IrOp::Shape2(_)
                | IrOp::Union2(_)
                | IrOp::Intersection2(_)
                | IrOp::Difference2 { .. }
                | IrOp::Offset2 { .. }
                | IrOp::Transform2 { .. }
                | IrOp::Path { .. }
        ) {
            return Err("field_from_solid expects a solid");
        }
        Ok(self.intern(IrOp::FFromSolid { solid }))
    }

    fn is_derived_field(&self, id: NodeId) -> bool {
        matches!(
            self.get(id).op,
            IrOp::FOffset { .. }
                | IrOp::FShell { .. }
                | IrOp::FLattice { .. }
                | IrOp::FDisplace { .. }
                | IrOp::FEdges { .. }
                | IrOp::FChamfer { .. }
                | IrOp::FFaces { .. }
                | IrOp::FBool { .. }
                | IrOp::FSmoothBool { .. }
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
                | IrOp::FLatticeGrad { .. }
                | IrOp::FWarp { .. }
                | IrOp::FieldFfd { .. }
                | IrOp::FieldSkin { .. }
                | IrOp::FPaint { .. }
                | IrOp::FPaintWhere { .. }
                | IrOp::FPaintDecal { .. }
                | IrOp::FPaintGradient { .. }
                | IrOp::FPaintByNormal { .. }
                | IrOp::FPaintCurvature { .. }
                | IrOp::FPaintTexture { .. }
                | IrOp::FRotate { .. }
                | IrOp::FScale { .. }
        )
    }

    fn is_field_node(&self, id: NodeId) -> bool {
        self.is_derived_field(id)
            || matches!(
                self.get(id).op,
                IrOp::FSphere { .. }
                    | IrOp::FPrim { .. }
                    | IrOp::FNoise { .. }
                    | IrOp::FTranslate { .. }
                    | IrOp::FSmoothUnion { .. }
                    | IrOp::FFromSolid { .. }
            )
    }

    /// Campo spostato di `delta` mm (> 0 espande, < 0 restringe).
    pub fn field_offset(&mut self, child: NodeId, delta: f64) -> Result<NodeId, &'static str> {
        if !delta.is_finite() {
            return Err("field offset must be finite");
        }
        if !self.is_field_node(child) {
            return Err("field_offset expects a field");
        }
        let delta = delta + 0.0;
        Ok(self.intern(IrOp::FOffset { child, delta }))
    }

    /// Parete interna di spessore `thickness` mm.
    pub fn field_shell(&mut self, child: NodeId, thickness: f64) -> Result<NodeId, &'static str> {
        if !thickness.is_finite() || thickness <= 0.0 {
            return Err("shell thickness must be finite and > 0");
        }
        if !self.is_field_node(child) {
            return Err("field_shell expects a field");
        }
        Ok(self.intern(IrOp::FShell { child, thickness }))
    }

    /// Reticolo gyroide dentro il campo `child`; `cell` e `thickness` in mm, entrambi > 0.
    pub fn field_lattice(
        &mut self,
        child: NodeId,
        cell: f64,
        thickness: f64,
    ) -> Result<NodeId, &'static str> {
        self.field_lattice_kind(child, cell, thickness, 0)
    }

    /// Come `field_lattice` con la famiglia TPMS (M-48c): 0 gyroide, 1 schwarz-p, 2 diamond.
    pub fn field_lattice_kind(
        &mut self,
        child: NodeId,
        cell: f64,
        thickness: f64,
        kind: u8,
    ) -> Result<NodeId, &'static str> {
        if kind > 2 {
            return Err("unknown lattice kind");
        }
        if !cell.is_finite() || cell <= 0.0 {
            return Err("lattice period must be finite and > 0");
        }
        if !thickness.is_finite() || thickness <= 0.0 {
            return Err("lattice thickness must be finite and > 0");
        }
        if !self.is_field_node(child) {
            return Err("field_lattice expects a field");
        }
        Ok(self.intern(IrOp::FLattice {
            child,
            cell,
            thickness,
            kind,
        }))
    }

    /// Spostamento da rumore: `amp` >= 0 e `scale` > 0 in mm, `seed` obbligatorio.
    pub fn field_displace(
        &mut self,
        child: NodeId,
        amp: f64,
        scale: f64,
        seed: i64,
    ) -> Result<NodeId, &'static str> {
        if !amp.is_finite() || amp < 0.0 {
            return Err("displace amplitude must be finite and >= 0");
        }
        if !scale.is_finite() || scale <= 0.0 {
            return Err("displace scale must be finite and > 0");
        }
        if !self.is_field_node(child) {
            return Err("field_displace expects a field");
        }
        let amp = amp + 0.0;
        Ok(self.intern(IrOp::FDisplace {
            child,
            amp,
            scale,
            seed,
        }))
    }

    fn norm_pos(pos: Option<(u8, f64, f64)>) -> Result<Option<(u8, f64, f64)>, &'static str> {
        match pos {
            None => Ok(None),
            Some((axis, lo, hi)) => {
                if axis > 2 {
                    return Err("edge position axis must be x, y or z");
                }
                if !lo.is_finite() || !hi.is_finite() || lo > hi {
                    return Err("edge position range must be finite with above <= below");
                }
                Ok(Some((axis, lo + 0.0, hi + 0.0)))
            }
        }
    }
    /// Regione di capsule attorno agli spigoli vivi di `solid` (M-44).
    pub fn field_edges(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
    ) -> Result<NodeId, &'static str> {
        self.field_edges_pos(solid, cos_angle, dir, kind, radius, None)
    }

    /// Come `field_edges` con filtro di posizione `(asse, min, max)` (M-44b).
    pub fn field_edges_pos(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
        pos: Option<(u8, f64, f64)>,
    ) -> Result<NodeId, &'static str> {
        self.field_edges_within(solid, cos_angle, dir, kind, radius, pos, None)
    }

    /// Come `field_edges_pos` con box di selezione `within` (M-44c).
    #[allow(clippy::too_many_arguments)]
    pub fn field_edges_on(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
        pos: Option<(u8, f64, f64)>,
        within: Option<[f64; 6]>,
        on: Option<NodeId>,
    ) -> Result<NodeId, &'static str> {
        if self.is_field_node(solid) {
            return Err("edges expects a solid");
        }
        if on.is_some_and(|o| !self.is_field_node(o)) {
            return Err("`faces` selector must be a field");
        }
        let pos = Self::norm_pos(pos)?;
        if !(cos_angle.is_finite() && (-1.0..=1.0).contains(&cos_angle)) {
            return Err("edge angle cosine must be in [-1, 1]");
        }
        if dir > 3 || kind > 2 {
            return Err("invalid edge selector");
        }
        if !radius.is_finite() || radius <= 0.0 {
            return Err("edge region radius must be finite and > 0");
        }
        let cos_angle = cos_angle + 0.0;
        let within = Self::norm_within(within)?;
        Ok(self.intern(IrOp::FEdges {
            solid,
            cos_angle,
            dir,
            kind,
            radius,
            pos,
            within,
            on,
        }))
    }

    /// Come `field_edges_on` senza regione `faces` (M-44c).
    #[allow(clippy::too_many_arguments)]
    pub fn field_edges_within(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
        pos: Option<(u8, f64, f64)>,
        within: Option<[f64; 6]>,
    ) -> Result<NodeId, &'static str> {
        self.field_edges_on(solid, cos_angle, dir, kind, radius, pos, within, None)
    }

    /// Cuneo di smusso `c` mm sugli spigoli convessi vivi di `solid` (M-44).
    pub fn field_chamfer(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
    ) -> Result<NodeId, &'static str> {
        self.field_chamfer_pos(solid, cos_angle, dir, c, None)
    }

    /// Come `field_chamfer` con filtro di posizione `(asse, min, max)` (M-44b).
    pub fn field_chamfer_pos(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
        pos: Option<(u8, f64, f64)>,
    ) -> Result<NodeId, &'static str> {
        self.field_chamfer_within(solid, cos_angle, dir, c, pos, None)
    }

    /// Come `field_chamfer_pos` con box di selezione `within` e regione `faces` `on`
    /// (M-44c, M-44d).
    #[allow(clippy::too_many_arguments)]
    pub fn field_chamfer_on(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
        pos: Option<(u8, f64, f64)>,
        within: Option<[f64; 6]>,
        on: Option<NodeId>,
    ) -> Result<NodeId, &'static str> {
        if self.is_field_node(solid) {
            return Err("chamfer expects a solid");
        }
        if on.is_some_and(|o| !self.is_field_node(o)) {
            return Err("`faces` selector must be a field");
        }
        let pos = Self::norm_pos(pos)?;
        if !(cos_angle.is_finite() && (-1.0..=1.0).contains(&cos_angle)) {
            return Err("edge angle cosine must be in [-1, 1]");
        }
        if dir > 3 {
            return Err("invalid edge selector");
        }
        if !c.is_finite() || c <= 0.0 {
            return Err("chamfer size must be finite and > 0");
        }
        let cos_angle = cos_angle + 0.0;
        let within = Self::norm_within(within)?;
        Ok(self.intern(IrOp::FChamfer {
            solid,
            cos_angle,
            dir,
            c,
            pos,
            within,
            on,
        }))
    }

    /// Come `field_chamfer_on` senza regione `faces` (M-44c).
    pub fn field_chamfer_within(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
        pos: Option<(u8, f64, f64)>,
        within: Option<[f64; 6]>,
    ) -> Result<NodeId, &'static str> {
        self.field_chamfer_on(solid, cos_angle, dir, c, pos, within, None)
    }

    fn norm_within(w: Option<[f64; 6]>) -> Result<Option<[f64; 6]>, &'static str> {
        match w {
            None => Ok(None),
            Some(w) => {
                if w.iter().any(|v| !v.is_finite()) || (0..3).any(|i| w[i] > w[3 + i]) {
                    return Err("edge within box must be finite with min <= max");
                }
                Ok(Some(w.map(|v| v + 0.0)))
            }
        }
    }

    /// Regione dei triangoli con normale vicina a `dir` (M-44c).
    pub fn field_faces(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        radius: f64,
    ) -> Result<NodeId, &'static str> {
        if self.is_field_node(solid) {
            return Err("faces expects a solid");
        }
        if !(cos_angle.is_finite() && (-1.0..=1.0).contains(&cos_angle)) {
            return Err("face angle cosine must be in [-1, 1]");
        }
        if dir > 5 {
            return Err("invalid face direction");
        }
        if !radius.is_finite() || radius <= 0.0 {
            return Err("face region radius must be finite and > 0");
        }
        let cos_angle = cos_angle + 0.0;
        Ok(self.intern(IrOp::FFaces {
            solid,
            cos_angle,
            dir,
            radius,
        }))
    }

    /// Booleana fra campi: 0 intersezione, 1 sottrazione, 2 unione (M-44).
    pub fn field_bool(&mut self, a: NodeId, b: NodeId, op: u8) -> Result<NodeId, &'static str> {
        if op > 2 {
            return Err("invalid field boolean");
        }
        if !self.is_field_node(a) || !self.is_field_node(b) {
            return Err("field boolean expects fields");
        }
        Ok(self.intern(IrOp::FBool { a, b, op }))
    }

    /// Booleana liscia fra campi (M-48b). `op` 0 intersezione, 1 differenza (a \ b).
    /// Rifiuta `k` non finito o non positivo e operandi che non sono campi.
    pub fn field_smooth_bool(
        &mut self,
        a: NodeId,
        b: NodeId,
        k: f64,
        op: u8,
    ) -> Result<NodeId, &'static str> {
        if !k.is_finite() || k <= 0.0 {
            return Err("smooth boolean radius must be finite and > 0");
        }
        if op > 1 {
            return Err("unknown smooth boolean");
        }
        if !self.is_field_node(a) || !self.is_field_node(b) {
            return Err("smooth boolean expects fields");
        }
        Ok(self.intern(IrOp::FSmoothBool { a, b, k, op }))
    }

    /// Ripetizione finita lungo `axis` (M-48e): `count` copie a passo `period` mm dall'origine.
    /// `count` = 1 restituisce il campo invariato.
    pub fn field_repeat(
        &mut self,
        child: NodeId,
        axis: u8,
        period: f64,
        count: u32,
    ) -> Result<NodeId, &'static str> {
        if axis > 2 {
            return Err("repeat axis must be x, y or z");
        }
        if !period.is_finite() {
            return Err("repeat period must be finite");
        }
        if count == 0 || count > 10_000 {
            return Err("repeat count must be between 1 and 10000");
        }
        if !self.is_field_node(child) {
            return Err("linear_pattern expects a field");
        }
        if count == 1 {
            return Ok(child);
        }
        if period == 0.0 {
            return Err("repeat period must be non-zero");
        }
        Ok(self.intern(IrOp::FRepeat {
            child,
            axis,
            period,
            count,
        }))
    }

    /// Specchio di un campo attorno al piano `axis = offset` (M-48e).
    pub fn field_mirror(
        &mut self,
        child: NodeId,
        axis: u8,
        offset: f64,
    ) -> Result<NodeId, &'static str> {
        if axis > 2 {
            return Err("mirror axis must be x, y or z");
        }
        if !offset.is_finite() {
            return Err("mirror offset must be finite");
        }
        if !self.is_field_node(child) {
            return Err("symmetric expects a field");
        }
        let offset = offset + 0.0;
        Ok(self.intern(IrOp::FMirror {
            child,
            axis,
            offset,
            union_both: false,
        }))
    }

    pub fn field_symmetric(
        &mut self,
        child: NodeId,
        axis: u8,
        offset: f64,
        keep_side: bool,
    ) -> Result<NodeId, &'static str> {
        if axis > 2 {
            return Err("symmetric axis must be x, y or z");
        }
        if !offset.is_finite() {
            return Err("symmetric offset must be finite");
        }
        if !self.is_field_node(child) {
            return Err("symmetric expects a field");
        }
        Ok(self.intern(IrOp::FMirror {
            child,
            axis,
            offset,
            union_both: !keep_side,
        }))
    }

    pub fn field_clip(
        &mut self,
        child: NodeId,
        normal: [f64; 3],
        offset: f64,
        keep_above: bool,
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) {
            return Err("clip expects a field");
        }
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if !len.is_finite() || len <= 1e-12 {
            return Err("clip normal must be non-zero");
        }
        if !offset.is_finite() {
            return Err("clip offset must be finite");
        }
        let normal = [normal[0] / len, normal[1] / len, normal[2] / len];
        Ok(self.intern(IrOp::FClip {
            child,
            normal,
            offset,
            keep_above,
        }))
    }

    pub fn field_inflate(
        &mut self,
        child: NodeId,
        mask: NodeId,
        amount: f64,
        falloff: f64,
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) || !self.is_field_node(mask) {
            return Err("inflate expects fields");
        }
        if !amount.is_finite() {
            return Err("inflate amount must be finite");
        }
        if !falloff.is_finite() || falloff <= 0.0 {
            return Err("inflate falloff must be finite and > 0");
        }
        Ok(self.intern(IrOp::FInflate {
            child,
            mask,
            amount,
            falloff,
        }))
    }

    pub fn field_crease(
        &mut self,
        child: NodeId,
        mask: NodeId,
        depth: f64,
        width: f64,
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) || !self.is_field_node(mask) {
            return Err("crease expects fields");
        }
        if !depth.is_finite() {
            return Err("crease depth must be finite");
        }
        if !width.is_finite() || width <= 0.0 {
            return Err("crease width must be finite and > 0");
        }
        Ok(self.intern(IrOp::FCrease {
            child,
            mask,
            depth,
            width,
        }))
    }

    /// Deforma un campo `child` lungo un percorso `Path3` (M-56).
    pub fn field_curve_deform(
        &mut self,
        child: NodeId,
        path: NodeId,
        axis: u8,
        up: [f64; 3],
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) {
            return Err("curve_deform expects a Field");
        }
        if !matches!(self.get(path).op, IrOp::Path { dim: 3, .. }) {
            return Err("curve_deform expects a Path3");
        }
        if axis > 2 {
            return Err("curve_deform axis must be 0 (X), 1 (Y), or 2 (Z)");
        }
        if !up.iter().all(|v| v.is_finite())
            || (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]) < 1e-12
        {
            return Err("curve_deform `up` vector must be finite and non-zero");
        }
        Ok(self.intern(IrOp::FCurveDeform {
            child,
            path,
            axis,
            up,
        }))
    }

    /// Offset variabile lineare lungo `axis` (M-54).
    pub fn field_var_offset(
        &mut self,
        child: NodeId,
        r0: f64,
        r1: f64,
        axis: u8,
        z0: f64,
        z1: f64,
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) {
            return Err("var_offset expects a Field");
        }
        if !r0.is_finite() || !r1.is_finite() || !z0.is_finite() || !z1.is_finite() {
            return Err("var_offset parameters must be finite");
        }
        if axis > 2 {
            return Err("var_offset axis must be 0, 1, or 2");
        }
        Ok(self.intern(IrOp::FVarOffset {
            child,
            r0,
            r1,
            axis,
            z0,
            z1,
        }))
    }

    /// Incisione di panel line lungo `path` (`Path3`) (M-49).
    pub fn field_panel_cut(
        &mut self,
        child: NodeId,
        path: NodeId,
        width: f64,
        depth: f64,
        bevel: f64,
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) {
            return Err("panel_cut expects a Field");
        }
        if !matches!(self.get(path).op, IrOp::Path { dim: 3, .. }) {
            return Err("panel_cut expects a Path3");
        }
        if !width.is_finite()
            || width <= 0.0
            || !depth.is_finite()
            || depth <= 0.0
            || !bevel.is_finite()
            || bevel < 0.0
        {
            return Err("panel_cut width/depth must be > 0 and bevel >= 0");
        }
        Ok(self.intern(IrOp::FPanelCut {
            child,
            path,
            width,
            depth,
            bevel,
        }))
    }

    /// Rilievo (`engrave == false`) o incisione (`engrave == true`) di una `Shape2` tramite `Frame` (M-49).
    #[allow(clippy::too_many_arguments)]
    pub fn field_emboss(
        &mut self,
        child: NodeId,
        shape: NodeId,
        origin: [f64; 3],
        x_axis: [f64; 3],
        y_axis: [f64; 3],
        z_axis: [f64; 3],
        depth: f64,
        engrave: bool,
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) {
            return Err("emboss/engrave expects a Field");
        }
        if !self.is_2d_node(shape) {
            return Err("emboss/engrave expects a Shape2");
        }
        if !depth.is_finite() || depth <= 0.0 {
            return Err("emboss/engrave depth must be > 0");
        }
        Ok(self.intern(IrOp::FEmboss {
            child,
            shape,
            origin,
            x_axis,
            y_axis,
            z_axis,
            depth,
            engrave,
        }))
    }

    /// Timbro/heightmap proiettato tramite `Frame` (M-49).
    #[allow(clippy::too_many_arguments)]
    pub fn field_stamp(
        &mut self,
        child: NodeId,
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
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) {
            return Err("stamp expects a Field");
        }
        if w < 2 || h < 2 || pixels.len() != (w as usize) * (h as usize) {
            return Err("stamp heightmap must be at least 2x2");
        }
        if !width.is_finite()
            || width <= 0.0
            || !height.is_finite()
            || height <= 0.0
            || !depth.is_finite()
        {
            return Err("stamp dimensions must be finite and > 0");
        }
        Ok(self.intern(IrOp::FStamp {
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
        }))
    }

    /// Deformazione di coordinate di un campo (M-32): `kind` 0 twist, 1 taper, 2 bend, 3 draft.
    /// Con `k == 0` e' l'identita' (ritorna `child`).
    pub fn field_warp(
        &mut self,
        child: NodeId,
        kind: u8,
        axis: u8,
        axis2: u8,
        k: f64,
        c: f64,
    ) -> Result<NodeId, &'static str> {
        if kind > 5 {
            return Err("unknown warp kind");
        }
        if axis > 2 || axis2 > 2 {
            return Err("warp axis must be x, y or z");
        }
        if !(k.is_finite() && c.is_finite()) {
            return Err("warp parameters must be finite");
        }
        if !self.is_field_node(child) {
            return Err("warp expects a field");
        }
        if matches!(kind, 2 | 4 | 5) && axis == axis2 {
            return Err("bend: `toward` must differ from `axis`");
        }
        if k == 0.0 {
            return Ok(child);
        }
        let axis2 = if matches!(kind, 2 | 4 | 5) { axis2 } else { 0 };
        let c = if matches!(kind, 3 | 5) { c + 0.0 } else { 0.0 };
        Ok(self.intern(IrOp::FWarp {
            child,
            kind,
            axis,
            axis2,
            k: k + 0.0,
            c,
        }))
    }

    /// Free-form deformation (M-32): reticolo `n` di punti di controllo sul box `[min, max]`.
    /// `offsets` ha `n[0] * n[1] * n[2]` spostamenti (x piu' lento, z piu' veloce). Ogni `n[i]`
    /// e' in `2..=32`. Con tutti gli spostamenti a zero e' l'identita' (ritorna `child`).
    pub fn field_ffd(
        &mut self,
        child: NodeId,
        min: [f64; 3],
        max: [f64; 3],
        n: [u32; 3],
        offsets: Vec<[f64; 3]>,
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) {
            return Err("ffd expects a field");
        }
        if min.iter().chain(max.iter()).any(|v| !v.is_finite()) {
            return Err("ffd bounds must be finite");
        }
        if (0..3).any(|i| min[i] >= max[i]) {
            return Err("ffd bounds need min < max on every axis");
        }
        if n.iter().any(|&c| !(2..=32).contains(&c)) {
            return Err("ffd grid size must be between 2 and 32 on every axis");
        }
        let expected = (n[0] as usize) * (n[1] as usize) * (n[2] as usize);
        if offsets.len() != expected {
            return Err("ffd grid must have n_x * n_y * n_z control points");
        }
        if offsets.iter().any(|o| o.iter().any(|v| !v.is_finite())) {
            return Err("ffd offsets must be finite");
        }
        if offsets.iter().all(|o| o.iter().all(|v| *v == 0.0)) {
            return Ok(child);
        }
        let min = min.map(|v| v + 0.0);
        let max = max.map(|v| v + 0.0);
        let offsets: Vec<[f64; 3]> = offsets
            .into_iter()
            .map(|o| [o[0] + 0.0, o[1] + 0.0, o[2] + 0.0])
            .collect();
        Ok(self.intern(IrOp::FieldFfd {
            child,
            min,
            max,
            n,
            offsets,
        }))
    }

    /// Posa a scheletro (M-32): `bones` (1..=256) con trasformazione affine finita e `falloff`
    /// in mm finito e > 0. Con tutte le ossa a identita' e' l'identita' (ritorna `child`).
    pub fn field_skin(
        &mut self,
        child: NodeId,
        bones: Vec<BoneData>,
        falloff: f64,
    ) -> Result<NodeId, &'static str> {
        if !self.is_field_node(child) {
            return Err("pose expects a field");
        }
        if bones.is_empty() || bones.len() > 256 {
            return Err("pose needs between 1 and 256 bones");
        }
        if !falloff.is_finite() || falloff <= 0.0 {
            return Err("pose falloff must be finite and > 0");
        }
        for b in &bones {
            if b.a.iter().chain(b.b.iter()).any(|v| !v.is_finite())
                || b.m.0.iter().any(|v| !v.is_finite())
            {
                return Err("pose bones must be finite");
            }
            if b.m.0[12] != 0.0 || b.m.0[13] != 0.0 || b.m.0[14] != 0.0 || b.m.0[15] != 1.0 {
                return Err("pose bone transforms must be affine");
            }
        }
        if bones.iter().all(|b| b.m == Mat4::IDENTITY) {
            return Ok(child);
        }
        let bones: Vec<BoneData> = bones
            .into_iter()
            .map(|b| BoneData {
                a: b.a.map(|v| v + 0.0),
                b: b.b.map(|v| v + 0.0),
                m: Mat4(b.m.0.map(|v| v + 0.0)),
            })
            .collect();
        Ok(self.intern(IrOp::FieldSkin {
            child,
            bones,
            falloff,
        }))
    }

    /// Reticolo TPMS con spessore lineare `thickness = [t0, t1]` mm fra le quote
    /// `range = [z0, z1]` lungo `axis` (M-48e). Con `t0 == t1` equivale a `field_lattice_kind`.
    pub fn field_lattice_grad(
        &mut self,
        child: NodeId,
        cell: f64,
        thickness: [f64; 2],
        axis: u8,
        range: [f64; 2],
        kind: u8,
    ) -> Result<NodeId, &'static str> {
        let [t0, t1] = thickness;
        let [z0, z1] = range;
        if t0 == t1 {
            return self.field_lattice_kind(child, cell, t0, kind);
        }
        if kind > 2 {
            return Err("unknown lattice kind");
        }
        if axis > 2 {
            return Err("lattice grade axis must be x, y or z");
        }
        if !cell.is_finite() || cell <= 0.0 {
            return Err("lattice period must be finite and > 0");
        }
        if !t0.is_finite() || t0 <= 0.0 || !t1.is_finite() || t1 <= 0.0 {
            return Err("lattice thickness and thickness_end must be finite and > 0");
        }
        if !z0.is_finite() || !z1.is_finite() || z0 == z1 {
            return Err("lattice grade_from and grade_to must be finite and different");
        }
        if !self.is_field_node(child) {
            return Err("field_lattice expects a field");
        }
        let (z0, z1) = (z0 + 0.0, z1 + 0.0);
        Ok(self.intern(IrOp::FLatticeGrad {
            child,
            cell,
            t0,
            t1,
            axis,
            z0,
            z1,
            kind,
        }))
    }
    /// Solido da un campo. Rifiuta `cell` non finita o non positiva e figli che non sono campi.
    fn is_any_field(&self, id: NodeId) -> bool {
        self.is_derived_field(id)
            || matches!(
                self.get(id).op,
                IrOp::FSphere { .. }
                    | IrOp::FPrim { .. }
                    | IrOp::FNoise { .. }
                    | IrOp::FTranslate { .. }
                    | IrOp::FSmoothUnion { .. }
                    | IrOp::FFromSolid { .. }
            )
    }

    pub fn field_to_solid(&mut self, field: NodeId, cell: f64) -> Result<NodeId, &'static str> {
        self.field_to_solid_adaptive(field, cell, Vec::new(), false)
    }

    pub fn field_to_solid_adaptive(
        &mut self,
        field: NodeId,
        cell: f64,
        detail: Vec<(NodeId, f64)>,
        adaptive_curvature: bool,
    ) -> Result<NodeId, &'static str> {
        if !cell.is_finite() || cell <= 0.0 {
            return Err("field cell must be finite and > 0");
        }
        if !self.is_any_field(field) {
            return Err("field_to_solid expects a field");
        }
        for (reg, dcell) in &detail {
            if !self.is_any_field(*reg) {
                return Err("detail region expects a field");
            }
            if !dcell.is_finite() || *dcell <= 0.0 {
                return Err("detail cell must be finite and > 0");
            }
        }
        Ok(self.intern(IrOp::FToSolid {
            field,
            cell,
            detail,
            adaptive_curvature,
        }))
    }

    /// Colore `0xRRGGBBAA` dove `region` (un campo) e' <= 0 (M-42a). Alpha 0 rifiutato;
    /// `child` e `region` devono essere campi.
    pub fn field_paint_where(
        &mut self,
        child: NodeId,
        region: NodeId,
        rgba: u32,
    ) -> Result<NodeId, &'static str> {
        if rgba & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        if !self.is_field_node(child) {
            return Err("paint_where expects a field");
        }
        if !self.is_field_node(region) {
            return Err("paint_where region must be a field");
        }
        Ok(self.intern(IrOp::FPaintWhere {
            child,
            region,
            rgba,
        }))
    }

    fn is_2d_node(&self, id: NodeId) -> bool {
        matches!(
            self.get(id).op,
            IrOp::Shape2(_)
                | IrOp::Union2(_)
                | IrOp::Intersection2(_)
                | IrOp::Difference2 { .. }
                | IrOp::Offset2 { .. }
                | IrOp::Transform2 { .. }
        )
    }

    /// Proietta una `Shape2` lungo un `Frame` (`[ox,oy,oz, xx,xy,xz, yx,yy,yz, zx,zy,zz]`) su un
    /// campo entro `depth` (M-52d).
    pub fn field_paint_decal(
        &mut self,
        child: NodeId,
        shape: NodeId,
        frame: [f64; 12],
        rgba: u32,
        depth: f64,
    ) -> Result<NodeId, &'static str> {
        if rgba & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        if !self.is_field_node(child) {
            return Err("paint_decal expects a field");
        }
        if !self.is_2d_node(shape) {
            return Err("paint_decal shape must be a Shape2");
        }
        if !depth.is_finite() || depth <= 0.0 {
            return Err("paint_decal depth must be finite and > 0");
        }
        if frame.iter().any(|x| !x.is_finite()) {
            return Err("paint_decal frame must be finite");
        }
        Ok(self.intern(IrOp::FPaintDecal {
            child,
            shape,
            frame,
            rgba,
            depth,
        }))
    }

    /// Proietta una `Shape2` lungo un `Frame` su un solido entro `depth` (M-52d).
    pub fn paint_decal(
        &mut self,
        child: NodeId,
        shape: NodeId,
        frame: [f64; 12],
        rgba: u32,
        depth: f64,
    ) -> Result<NodeId, &'static str> {
        if rgba & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        if self.is_field_node(child)
            || self.is_2d_node(child)
            || matches!(self.get(child).op, IrOp::Path { .. })
        {
            return Err("paint_decal expects a solid");
        }
        if !self.is_2d_node(shape) {
            return Err("paint_decal shape must be a Shape2");
        }
        if !depth.is_finite() || depth <= 0.0 {
            return Err("paint_decal depth must be finite and > 0");
        }
        if frame.iter().any(|x| !x.is_finite()) {
            return Err("paint_decal frame must be finite");
        }
        Ok(self.intern(IrOp::PaintDecal {
            child,
            shape,
            frame,
            rgba,
            depth,
        }))
    }

    pub fn paint_where(
        &mut self,
        child: NodeId,
        region: NodeId,
        rgba: u32,
    ) -> Result<NodeId, &'static str> {
        if rgba & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        if self.is_field_node(child)
            || self.is_2d_node(child)
            || matches!(self.get(child).op, IrOp::Path { .. })
        {
            return Err("paint_where expects a solid or field");
        }
        if !self.is_field_node(region) {
            return Err("paint_where region must be a field");
        }
        Ok(self.intern(IrOp::PaintWhere {
            child,
            region,
            rgba,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_gradient(
        &mut self,
        child: NodeId,
        p0: [f64; 3],
        p1: [f64; 3],
        axis: u8,
        use_axis: bool,
        from: u32,
        to: u32,
    ) -> Result<NodeId, &'static str> {
        if from & 0xFF == 0 || to & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        if !use_axis {
            let d2 = (p1[0] - p0[0]).powi(2) + (p1[1] - p0[1]).powi(2) + (p1[2] - p0[2]).powi(2);
            if !d2.is_finite() || d2 <= 1e-12 {
                return Err("gradient p0 and p1 must be distinct and finite");
            }
        }
        if self.is_field_node(child) {
            Ok(self.intern(IrOp::FPaintGradient {
                child,
                p0,
                p1,
                axis,
                use_axis,
                from,
                to,
            }))
        } else if self.is_2d_node(child) || matches!(self.get(child).op, IrOp::Path { .. }) {
            Err("gradient expects a solid or field")
        } else {
            Ok(self.intern(IrOp::PaintGradient {
                child,
                p0,
                p1,
                axis,
                use_axis,
                from,
                to,
            }))
        }
    }

    pub fn paint_by_normal(
        &mut self,
        child: NodeId,
        dir: [f64; 3],
        cos_angle: f64,
        rgba: u32,
    ) -> Result<NodeId, &'static str> {
        if rgba & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !len.is_finite() || len <= 1e-12 {
            return Err("paint_by_normal dir must be non-zero");
        }
        let dir = [dir[0] / len, dir[1] / len, dir[2] / len];
        if !cos_angle.is_finite() {
            return Err("paint_by_normal angle must be finite");
        }
        if self.is_field_node(child) {
            Ok(self.intern(IrOp::FPaintByNormal {
                child,
                dir,
                cos_angle,
                rgba,
            }))
        } else if self.is_2d_node(child) || matches!(self.get(child).op, IrOp::Path { .. }) {
            Err("paint_by_normal expects a solid or field")
        } else {
            Ok(self.intern(IrOp::PaintByNormal {
                child,
                dir,
                cos_angle,
                rgba,
            }))
        }
    }

    pub fn paint_curvature(
        &mut self,
        child: NodeId,
        threshold: f64,
        convex: bool,
        rgba: u32,
    ) -> Result<NodeId, &'static str> {
        if rgba & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        if !threshold.is_finite() || threshold < 0.0 {
            return Err("curvature threshold must be finite and >= 0");
        }
        if self.is_field_node(child) {
            Ok(self.intern(IrOp::FPaintCurvature {
                child,
                threshold,
                convex,
                rgba,
            }))
        } else if self.is_2d_node(child) || matches!(self.get(child).op, IrOp::Path { .. }) {
            Err("paint_curvature expects a solid or field")
        } else {
            Ok(self.intern(IrOp::PaintCurvature {
                child,
                threshold,
                convex,
                rgba,
            }))
        }
    }

    pub fn paint_texture(
        &mut self,
        child: NodeId,
        kind: u8,
        scale: f64,
        seed: i64,
        from: u32,
        to: u32,
    ) -> Result<NodeId, &'static str> {
        if from & 0xFF == 0 || to & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        if !scale.is_finite() || scale <= 0.0 {
            return Err("paint texture scale must be finite and > 0");
        }
        if self.is_field_node(child) {
            Ok(self.intern(IrOp::FPaintTexture {
                child,
                kind,
                scale,
                seed,
                from,
                to,
            }))
        } else if self.is_2d_node(child) || matches!(self.get(child).op, IrOp::Path { .. }) {
            Err("paint texture expects a solid or field")
        } else {
            Ok(self.intern(IrOp::PaintTexture {
                child,
                kind,
                scale,
                seed,
                from,
                to,
            }))
        }
    }

    /// Colore `0xRRGGBBAA` su un campo (M-52). Alpha 0 e' rifiutato; `paint(paint(f, c1), c2)`
    /// diventa `paint(f, c2)`. Il figlio deve essere un campo.
    pub fn field_paint(&mut self, child: NodeId, rgba: u32) -> Result<NodeId, &'static str> {
        if rgba & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        let child = match self.get(child).op {
            IrOp::FPaint { child: inner, .. } => inner,
            _ => child,
        };
        if !self.is_field_node(child) {
            return Err("paint expects a field");
        }
        Ok(self.intern(IrOp::FPaint { child, rgba }))
    }

    /// Colore `0xRRGGBBAA` su un solido (M-40). Alpha 0 e' rifiutato (0 = nessun colore);
    /// `paint(paint(x, c1), c2)` diventa `paint(x, c2)`: l'ultimo colore vince.
    pub fn paint(&mut self, child: NodeId, rgba: u32) -> Result<NodeId, &'static str> {
        if rgba & 0xFF == 0 {
            return Err("paint color must have alpha > 0");
        }
        let child = match self.get(child).op {
            IrOp::Paint { child: inner, .. } => inner,
            _ => child,
        };
        if self.is_field_node(child)
            || matches!(
                self.get(child).op,
                IrOp::Shape2(_)
                    | IrOp::Union2(_)
                    | IrOp::Intersection2(_)
                    | IrOp::Difference2 { .. }
                    | IrOp::Offset2 { .. }
                    | IrOp::Transform2 { .. }
                    | IrOp::Path { .. }
            )
        {
            return Err("paint expects a solid");
        }
        Ok(self.intern(IrOp::Paint { child, rgba }))
    }

    /// Suddivide gli spigoli piu' lunghi di `max_edge` mm (M-31a): identita' geometrica.
    pub fn refine(&mut self, child: NodeId, max_edge: f64) -> Result<NodeId, &'static str> {
        if !max_edge.is_finite() || max_edge <= 0.0 {
            return Err("refine `max_edge` must be finite and > 0");
        }
        if self.is_field_node(child)
            || matches!(
                self.get(child).op,
                IrOp::Shape2(_)
                    | IrOp::Union2(_)
                    | IrOp::Intersection2(_)
                    | IrOp::Difference2 { .. }
                    | IrOp::Offset2 { .. }
                    | IrOp::Transform2 { .. }
                    | IrOp::Path { .. }
            )
        {
            return Err("refine expects a solid");
        }
        let max_edge = max_edge + 0.0;
        Ok(self.intern(IrOp::Refine { child, max_edge }))
    }

    fn is_non_solid_node(&self, id: NodeId) -> bool {
        self.is_field_node(id)
            || matches!(
                self.get(id).op,
                IrOp::Shape2(_)
                    | IrOp::Union2(_)
                    | IrOp::Intersection2(_)
                    | IrOp::Difference2 { .. }
                    | IrOp::Offset2 { .. }
                    | IrOp::Transform2 { .. }
                    | IrOp::Path { .. }
            )
    }

    /// Smoothing dei vertici di un solido (M-31b), senza preservare gli spigoli.
    /// Equivale a `smooth_ex(.., preserve_edges = 0, ..)`.
    pub fn smooth(
        &mut self,
        child: NodeId,
        iterations: u32,
        lambda: f64,
        taubin: u8,
    ) -> Result<NodeId, &'static str> {
        self.smooth_ex(
            child,
            iterations,
            lambda,
            taubin,
            0,
            std::f64::consts::FRAC_PI_6,
        )
    }

    /// Smoothing con `preserve_edges` (0/1) e `angle` in rad, in `[0, pi]` (M-31b/M-45).
    /// Con `preserve_edges == 0` l'angolo e' ignorato e normalizzato al default (30 gradi),
    /// cosi' `smooth` e `smooth_ex(.., 0, ..)` producono lo stesso nodo.
    pub fn smooth_ex(
        &mut self,
        child: NodeId,
        iterations: u32,
        lambda: f64,
        taubin: u8,
        preserve_edges: u8,
        angle: f64,
    ) -> Result<NodeId, &'static str> {
        if iterations == 0 || iterations > 1000 {
            return Err("smooth `iterations` must be between 1 and 1000");
        }
        if !(lambda.is_finite() && lambda > 0.0 && lambda <= 1.0) {
            return Err("smooth `lambda` must be in (0, 1]");
        }
        if taubin > 1 {
            return Err("unknown smooth method");
        }
        if preserve_edges > 1 {
            return Err("smooth `preserve_edges` must be 0 or 1");
        }
        if !(angle.is_finite() && (0.0..=std::f64::consts::PI).contains(&angle)) {
            return Err("smooth `angle` must be between 0 and 180 degrees");
        }
        if self.is_non_solid_node(child) {
            return Err("smooth expects a solid");
        }
        let lambda = lambda + 0.0;
        let angle = if preserve_edges == 0 {
            std::f64::consts::FRAC_PI_6
        } else {
            angle + 0.0
        };
        Ok(self.intern(IrOp::Smooth {
            child,
            iterations,
            lambda,
            taubin,
            preserve_edges,
            angle,
        }))
    }

    /// Semplificazione per edge-collapse con quadriche, errore massimo `tolerance` mm (M-31b).
    pub fn simplify(&mut self, child: NodeId, tolerance: f64) -> Result<NodeId, &'static str> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err("simplify `tolerance` must be finite and > 0");
        }
        if self.is_non_solid_node(child) {
            return Err("simplify expects a solid");
        }
        let tolerance = tolerance + 0.0;
        Ok(self.intern(IrOp::Simplify { child, tolerance }))
    }
    pub fn union(&mut self, children: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Union(children))
    }

    pub fn difference(&mut self, base: NodeId, subtract: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Difference { base, subtract })
    }

    pub fn intersection(&mut self, children: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Intersection(children))
    }

    pub fn transform(&mut self, child: NodeId, matrix: Mat4) -> NodeId {
        self.intern(IrOp::Transform { child, matrix })
    }
}

/// Output serializzabile della valutazione di un modulo Sloth, pronto per il kernel (M-07) e l'exporter (M-11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrArtifact {
    pub name: String,
    pub root: NodeId,
    pub root_hash: IrHash,
    pub nodes: Vec<IrNode>,
}

impl IrArtifact {
    /// Versione compatta: SOLO per chi valuta `nodes` da soli. `root` e gli id sono rimappati e
    /// NON sono più validi sull'arena originale.
    ///
    /// Costruisce l'artefatto con i soli nodi raggiungibili da `root`.
    ///
    /// L'arena contiene i nodi di *tutti* gli artefatti del modulo: copiarla intera in ogni
    /// artefatto costa O(artefatti × nodi). Qui si tengono solo i nodi raggiungibili,
    /// nell'ordine originale (quindi figli sempre prima dei genitori) e con `NodeId`
    /// rinumerati in modo denso; `root` è rimappato di conseguenza. Gli `IrHash` non cambiano,
    /// perciò cache e `root_hash` restano validi.
    pub fn from_arena_compact(name: impl Into<String>, arena: &IrArena, root: NodeId) -> Self {
        let mut reachable = vec![false; arena.nodes().len()];
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if std::mem::replace(&mut reachable[id.0 as usize], true) {
                continue;
            }
            arena.get(id).op.for_each_child(|c| stack.push(c));
        }

        let mut remap = vec![u32::MAX; reachable.len()];
        let mut nodes = Vec::new();
        for node in arena.nodes() {
            if !reachable[node.id.0 as usize] {
                continue;
            }
            let new_id = NodeId(nodes.len() as u32);
            remap[node.id.0 as usize] = new_id.0;
            let mut n = node.clone();
            n.id = new_id;
            n.op.map_children(|c| NodeId(remap[c.0 as usize]));
            nodes.push(n);
        }

        Self {
            name: name.into(),
            root: NodeId(remap[root.0 as usize]),
            root_hash: arena.hash_of(root),
            nodes,
        }
    }

    /// Copia l'intera arena, `root` invariato (comportamento storico): `root` resta un id valido
    /// per l'arena originale.
    pub fn from_arena(name: impl Into<String>, arena: &IrArena, root: NodeId) -> Self {
        Self {
            name: name.into(),
            root,
            root_hash: arena.hash_of(root),
            nodes: arena.nodes().to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_keeps_only_reachable_nodes_and_remaps_ids() {
        let mut a = IrArena::new();
        let _unused = a.box3(1.0, 1.0, 1.0, false);
        let b = a.box3(2.0, 2.0, 2.0, true);
        let c = a.cylinder(1.0, 1.0, 3.0, 12, true);
        let _unused2 = a.sphere(5.0, 8);
        let d = a.difference(b, vec![c]);
        let t = a.transform(d, Mat4::translation(1.0, 0.0, 0.0));

        let full = IrArtifact::from_arena("p", &a, t);
        let lean = IrArtifact::from_arena_compact("p", &a, t);
        assert_eq!(full.nodes.len(), a.nodes().len());
        assert_eq!(lean.nodes.len(), 4); // box, cylinder, difference, transform
        assert_eq!(lean.root_hash, full.root_hash);
        assert_eq!(lean.nodes[lean.root.0 as usize].hash, lean.root_hash);
        // ids densi, figli prima dei genitori, hash invariati
        for (i, n) in lean.nodes.iter().enumerate() {
            assert_eq!(n.id.0 as usize, i);
            n.op.for_each_child(|c| assert!((c.0 as usize) < i));
        }
        // gli hash ricalcolati dai figli rimappati coincidono con quelli memorizzati
        for n in &lean.nodes {
            let h = n.op.compute_hash(|c| lean.nodes[c.0 as usize].hash);
            assert_eq!(h, n.hash);
        }
    }
}

#[cfg(test)]
mod field_ir_tests {
    use super::*;

    fn blob(a: &mut IrArena, r: f64, dx: f64, k: f64) -> NodeId {
        let s1 = a.field_sphere(r).unwrap();
        let s2 = a.field_sphere(r).unwrap();
        let s2 = a.field_translate(s2, [dx, 0.0, 0.0]).unwrap();
        a.field_smooth_union(s1, s2, k).unwrap()
    }

    #[test]
    fn same_tree_same_hash_across_arenas() {
        let mut a = IrArena::new();
        let mut b = IrArena::new();
        let x = blob(&mut a, 5.0, 6.0, 2.0);
        let y = blob(&mut b, 5.0, 6.0, 2.0);
        assert!(a.get(x).hash == b.get(y).hash);
    }

    #[test]
    fn hash_consing_dedups_identical_trees() {
        let mut a = IrArena::new();
        let x = blob(&mut a, 5.0, 6.0, 2.0);
        let n = a.nodes().len();
        let y = blob(&mut a, 5.0, 6.0, 2.0);
        assert!(x == y);
        assert_eq!(a.nodes().len(), n);
    }

    #[test]
    fn different_parameters_give_different_hashes() {
        let mut a = IrArena::new();
        let base = blob(&mut a, 5.0, 6.0, 2.0);
        for other in [
            blob(&mut a, 5.5, 6.0, 2.0),
            blob(&mut a, 5.0, 6.5, 2.0),
            blob(&mut a, 5.0, 6.0, 2.5),
        ] {
            assert!(a.get(base).hash != a.get(other).hash);
        }
    }

    #[test]
    fn children_are_visited_in_declaration_order() {
        let mut a = IrArena::new();
        let s1 = a.field_sphere(1.0).unwrap();
        let s2 = a.field_sphere(2.0).unwrap();
        let u = a.field_smooth_union(s1, s2, 0.5).unwrap();
        let t = a.field_translate(s1, [1.0, 0.0, 0.0]).unwrap();
        let visit = |a: &IrArena, id: NodeId| {
            let mut v = Vec::new();
            a.get(id).op.for_each_child(|c| v.push(c));
            v
        };
        assert!(visit(&a, s1).is_empty());
        assert!(visit(&a, t) == vec![s1]);
        assert!(visit(&a, u) == vec![s1, s2]);
    }

    #[test]
    fn constructors_reject_non_finite_and_non_positive() {
        let mut a = IrArena::new();
        let s = a.field_sphere(1.0).unwrap();
        assert!(a.field_sphere(f64::NAN).is_err());
        assert!(a.field_sphere(f64::INFINITY).is_err());
        assert!(a.field_sphere(0.0).is_err());
        assert!(a.field_translate(s, [f64::NAN, 0.0, 0.0]).is_err());
        assert!(a.field_translate(s, [0.0, f64::NEG_INFINITY, 0.0]).is_err());
        assert!(a.field_smooth_union(s, s, f64::NAN).is_err());
        assert!(a.field_smooth_union(s, s, 0.0).is_err());
    }

    #[test]
    fn negative_zero_offset_hashes_like_zero() {
        let mut a = IrArena::new();
        let s = a.field_sphere(1.0).unwrap();
        let p = a.field_translate(s, [0.0, 0.0, 0.0]).unwrap();
        let n = a.field_translate(s, [-0.0, -0.0, -0.0]).unwrap();
        assert!(p == n);
    }
}

#[cfg(test)]
mod paint_ir_tests {
    use super::*;

    const RED: u32 = 0xFF00_00FF;
    const BLUE: u32 = 0x0000_FFFF;

    #[test]
    fn paint_has_its_own_hash_depending_on_color() {
        let mut a = IrArena::new();
        let b = a.box3(1.0, 2.0, 3.0, true);
        let r = a.paint(b, RED).unwrap();
        let u = a.paint(b, BLUE).unwrap();
        assert!(a.get(r).hash != a.get(b).hash);
        assert!(a.get(r).hash != a.get(u).hash);
        assert!(a.paint(b, RED).unwrap() == r);
    }

    #[test]
    fn same_paint_same_hash_across_arenas() {
        let mut a = IrArena::new();
        let mut c = IrArena::new();
        let x = a.box3(1.0, 2.0, 3.0, true);
        let y = c.box3(1.0, 2.0, 3.0, true);
        let px = a.paint(x, RED).unwrap();
        let py = c.paint(y, RED).unwrap();
        assert!(a.get(px).hash == c.get(py).hash);
    }

    #[test]
    fn last_paint_wins_and_children_are_visited() {
        let mut a = IrArena::new();
        let b = a.box3(1.0, 1.0, 1.0, true);
        let r = a.paint(b, RED).unwrap();
        let rb = a.paint(r, BLUE).unwrap();
        assert!(rb == a.paint(b, BLUE).unwrap());
        let mut v = Vec::new();
        a.get(rb).op.for_each_child(|c| v.push(c));
        assert!(v == vec![b]);
    }

    #[test]
    fn rejects_transparent_and_non_solids() {
        let mut a = IrArena::new();
        let b = a.box3(1.0, 1.0, 1.0, true);
        assert!(a.paint(b, 0xFFFF_FF00).is_err());
        let f = a.field_sphere(1.0).unwrap();
        assert!(a.paint(f, RED).is_err());
        let reg = sloth_geom2::Region::polygon(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], &[]).unwrap();
        let s = a.shape2(reg);
        assert!(a.paint(s, RED).is_err());
    }

    #[test]
    fn compact_artifact_keeps_paint_hashes() {
        let mut a = IrArena::new();
        let b = a.box3(1.0, 1.0, 1.0, true);
        let r = a.paint(b, RED).unwrap();
        let lean = IrArtifact::from_arena_compact("p", &a, r);
        for n in &lean.nodes {
            let h = n.op.compute_hash(|c| lean.nodes[c.0 as usize].hash);
            assert_eq!(h, n.hash);
        }
    }
}
#[cfg(test)]
mod field_solid_ir_tests {
    use super::*;

    #[test]
    fn cell_is_part_of_the_hash() {
        let mut a = IrArena::new();
        let s = a.field_sphere(2.0).unwrap();
        let n1 = a.field_to_solid(s, 0.5).unwrap();
        let n2 = a.field_to_solid(s, 0.25).unwrap();
        assert!(a.get(n1).hash != a.get(n2).hash);
        assert!(a.field_to_solid(s, 0.5).unwrap() == n1);
    }

    #[test]
    fn rejects_bad_cell_and_non_field_child() {
        let mut a = IrArena::new();
        let s = a.field_sphere(2.0).unwrap();
        for c in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(a.field_to_solid(s, c).is_err());
        }
        let b = a.box3(1.0, 1.0, 1.0, true);
        assert!(a.field_to_solid(b, 0.5).is_err());
    }

    #[test]
    fn child_is_visited() {
        let mut a = IrArena::new();
        let s = a.field_sphere(2.0).unwrap();
        let n = a.field_to_solid(s, 0.5).unwrap();
        let mut v = Vec::new();
        a.get(n).op.for_each_child(|c| v.push(c));
        assert!(v == vec![s]);
    }
}

#[cfg(test)]
mod field_paint_ir_tests {
    use super::*;

    const RED: u32 = 0xFF00_00FF;
    const BLUE: u32 = 0x0000_FFFF;

    #[test]
    fn field_paint_hash_depends_on_color_and_child() {
        let mut a = IrArena::new();
        let s = a.field_sphere(2.0).unwrap();
        let r = a.field_paint(s, RED).unwrap();
        let u = a.field_paint(s, BLUE).unwrap();
        assert!(a.get(r).hash != a.get(s).hash);
        assert!(a.get(r).hash != a.get(u).hash);
        assert!(a.field_paint(s, RED).unwrap() == r);
    }

    #[test]
    fn field_paint_last_color_wins() {
        let mut a = IrArena::new();
        let s = a.field_sphere(2.0).unwrap();
        let r = a.field_paint(s, RED).unwrap();
        let rb = a.field_paint(r, BLUE).unwrap();
        assert!(rb == a.field_paint(s, BLUE).unwrap());
    }

    #[test]
    fn field_paint_rejects_transparent_and_non_fields() {
        let mut a = IrArena::new();
        let s = a.field_sphere(2.0).unwrap();
        assert!(a.field_paint(s, 0xFFFF_FF00).is_err());
        let b = a.box3(1.0, 1.0, 1.0, true);
        assert!(a.field_paint(b, RED).is_err());
        // `paint` su solido continua a rifiutare i campi
        assert!(a.paint(s, RED).is_err());
    }

    #[test]
    fn painted_field_is_a_field_and_converts_to_solid() {
        let mut a = IrArena::new();
        let s = a.field_sphere(2.0).unwrap();
        let r = a.field_paint(s, RED).unwrap();
        let m = a.field_translate(r, [1.0, 0.0, 0.0]).unwrap();
        assert!(a.field_to_solid(r, 0.5).is_ok());
        assert!(a.field_to_solid(m, 0.5).is_ok());
        assert!(a.field_smooth_union(r, s, 1.0).is_ok());
    }
}

#[cfg(test)]
mod field_paint_where_ir_tests {
    use super::*;

    const RED: u32 = 0xFF00_00FF;
    const BLUE: u32 = 0x0000_FFFF;

    #[test]
    fn paint_where_hash_depends_on_region_and_color() {
        let mut a = IrArena::new();
        let s = a.field_sphere(5.0).unwrap();
        let r1 = a.field_sphere(1.0).unwrap();
        let r2 = a.field_sphere(2.0).unwrap();
        let x = a.field_paint_where(s, r1, RED).unwrap();
        let y = a.field_paint_where(s, r2, RED).unwrap();
        let z = a.field_paint_where(s, r1, BLUE).unwrap();
        assert!(a.get(x).hash != a.get(y).hash);
        assert!(a.get(x).hash != a.get(z).hash);
        assert!(a.field_paint_where(s, r1, RED).unwrap() == x);
    }

    #[test]
    fn paint_where_rejects_bad_arguments_and_children_are_visited() {
        let mut a = IrArena::new();
        let s = a.field_sphere(5.0).unwrap();
        let r = a.field_sphere(1.0).unwrap();
        let b = a.box3(1.0, 1.0, 1.0, true);
        assert!(a.field_paint_where(s, r, 0xFFFF_FF00).is_err());
        assert!(a.field_paint_where(b, r, RED).is_err());
        assert!(a.field_paint_where(s, b, RED).is_err());
        let p = a.field_paint_where(s, r, RED).unwrap();
        let mut seen = Vec::new();
        a.get(p).op.for_each_child(|c| seen.push(c));
        assert_eq!(seen.len(), 2);
        assert!(a.field_to_solid(p, 0.5).is_ok());
    }
}

#[cfg(test)]
mod deform_ir_tests {
    use super::*;

    fn bone(m: Mat4) -> BoneData {
        BoneData {
            a: [0.0, 0.0, 0.0],
            b: [0.0, 0.0, 10.0],
            m,
        }
    }

    #[test]
    fn ffd_is_identity_when_offsets_are_zero_and_validates() {
        let mut a = IrArena::new();
        let s = a.field_sphere(5.0).unwrap();
        let (lo, hi) = ([-6.0; 3], [6.0; 3]);
        let zero = vec![[0.0; 3]; 8];
        assert!(a.field_ffd(s, lo, hi, [2, 2, 2], zero.clone()).unwrap() == s);

        let mut moved = zero.clone();
        moved[7] = [1.0, 0.0, 0.0];
        let f = a.field_ffd(s, lo, hi, [2, 2, 2], moved.clone()).unwrap();
        assert!(f != s);
        assert!(a.field_ffd(s, lo, hi, [2, 2, 2], moved.clone()).unwrap() == f);
        assert!(a.field_offset(f, 1.0).is_ok());
        let mut seen = Vec::new();
        a.get(f).op.for_each_child(|c| seen.push(c));
        assert_eq!(seen, vec![s]);

        assert!(
            a.field_ffd(s, lo, hi, [2, 2, 2], vec![[0.0; 3]; 7])
                .is_err()
        );
        assert!(
            a.field_ffd(s, lo, hi, [1, 2, 2], vec![[0.0; 3]; 4])
                .is_err()
        );
        assert!(a.field_ffd(s, hi, lo, [2, 2, 2], moved.clone()).is_err());
        let mut nan = moved;
        nan[0] = [f64::NAN, 0.0, 0.0];
        assert!(a.field_ffd(s, lo, hi, [2, 2, 2], nan).is_err());
        let b = a.box3(1.0, 1.0, 1.0, true);
        assert!(a.field_ffd(b, lo, hi, [2, 2, 2], zero).is_err());
    }

    #[test]
    fn skin_is_identity_for_identity_bones_and_validates() {
        let mut a = IrArena::new();
        let s = a.field_sphere(5.0).unwrap();
        assert!(a.field_skin(s, vec![bone(Mat4::IDENTITY)], 5.0).unwrap() == s);

        let t = bone(Mat4::translation(1.0, 0.0, 0.0));
        let k = a.field_skin(s, vec![t], 5.0).unwrap();
        assert!(k != s);
        assert!(a.field_skin(s, vec![t], 6.0).unwrap() != k);
        assert!(a.field_skin(s, vec![t], 5.0).unwrap() == k);

        assert!(a.field_skin(s, Vec::new(), 5.0).is_err());
        assert!(a.field_skin(s, vec![t], 0.0).is_err());
        let mut proj = Mat4::IDENTITY;
        proj.0[15] = 2.0;
        assert!(a.field_skin(s, vec![bone(proj)], 5.0).is_err());
        let bx = a.box3(1.0, 1.0, 1.0, true);
        assert!(a.field_skin(bx, vec![t], 5.0).is_err());
    }

    #[test]
    fn smooth_edges_options_are_validated_and_hashed_only_when_active() {
        let mut a = IrArena::new();
        let b = a.box3(2.0, 2.0, 2.0, true);
        let plain = a.smooth(b, 3, 0.5, 0).unwrap();
        // senza preserve_edges l'angolo e' ininfluente: stesso nodo
        assert!(a.smooth_ex(b, 3, 0.5, 0, 0, 1.0).unwrap() == plain);
        let keep = a.smooth_ex(b, 3, 0.5, 0, 1, 0.5).unwrap();
        assert!(keep != plain);
        assert!(a.smooth_ex(b, 3, 0.5, 0, 1, 0.6).unwrap() != keep);
        assert!(a.smooth_ex(b, 3, 0.5, 0, 1, 0.5).unwrap() == keep);
        assert!(a.smooth_ex(b, 3, 0.5, 0, 1, -0.1).is_err());
        assert!(a.smooth_ex(b, 3, 0.5, 0, 1, 4.0).is_err());
        assert!(a.smooth_ex(b, 3, 0.5, 0, 1, f64::NAN).is_err());
        assert!(a.smooth_ex(b, 3, 0.5, 0, 2, 0.5).is_err());
        assert!(a.smooth_ex(b, 3, 0.5, 2, 0, 0.5).is_err());
    }
}
