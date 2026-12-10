// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Nodi dell'Intermediate Representation geometrica (CSG DAG) di Sloth (M-06).

use crate::hash::{IrHash, IrHasher};
use serde::{Deserialize, Serialize};
use sloth_geom2::Region;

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

/// Osso di uno scheletro di posa (M-32): segmento `a`-`b` in mm e trasformazione `m` applicata
/// ai punti che l'osso governa. Solo dati: la posa viene risolta in `sloth-eval`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BoneData {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub m: Mat4,
}

/// Angolo di default di `smooth` con `preserve_edges` (30 gradi, in rad).
fn default_smooth_angle() -> f64 {
    std::f64::consts::FRAC_PI_6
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
    Sphere {
        r: f64,
        segments: u32,
    },
    /// Toro con raggio maggiore e minore in mm.
    Torus {
        major_r: f64,
        minor_r: f64,
        major_segments: u32,
        minor_segments: u32,
    },
    /// Poliedro esplicito definito da vertici in mm e triangoli orientati CCW.
    Polyhedron {
        vertices: Vec<[f64; 3]>,
        triangles: Vec<[u32; 3]>,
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
    Difference {
        base: NodeId,
        subtract: Vec<NodeId>,
    },
    /// Intersezione booleana (commutativa: figli ordinati per `IrHash` nell'arena).
    Intersection(Vec<NodeId>),
    /// Inviluppo convesso (convex hull).
    Hull(Vec<NodeId>),
    /// Trasformazione affine 4x4.
    Transform {
        child: NodeId,
        matrix: Mat4,
    },
    /// Smusso (chamfer) sugli spigoli.
    Chamfer {
        child: NodeId,
        distance: f64,
    },
    /// Colore RGBA (`0xRRGGBBAA`, alpha > 0) applicato a un solido: geometricamente un'identita'.
    /// Il valore e' anche l'id di regione dei triangoli (0 = nessun colore). M-40.
    Paint {
        child: NodeId,
        rgba: u32,
    },
    /// Proiezione di una `Shape2` lungo un `Frame` (origin, x, y, z) su un solido entro `depth` (M-52d).
    PaintDecal {
        child: NodeId,
        shape: NodeId,
        frame: [f64; 12],
        rgba: u32,
        depth: f64,
    },
    /// Colore su solido dove `region` (un Field) e' <= 0 (M-42).
    PaintWhere {
        child: NodeId,
        region: NodeId,
        rgba: u32,
    },
    /// Gradiente Oklab su solido tra `from` e `to` (M-42).
    PaintGradient {
        child: NodeId,
        p0: [f64; 3],
        p1: [f64; 3],
        axis: u8,
        use_axis: bool,
        from: u32,
        to: u32,
    },
    /// Colora le facce di un solido con normale entro `cos_angle` da `dir` (M-42).
    PaintByNormal {
        child: NodeId,
        dir: [f64; 3],
        cos_angle: f64,
        rgba: u32,
    },
    /// Colora cavita' (`convex: false`) o spigoli esposti (`convex: true`) di un solido (M-42).
    PaintCurvature {
        child: NodeId,
        threshold: f64,
        convex: bool,
        rgba: u32,
    },
    /// Texture procedurale (`kind: 0=noise, 1=worley`) su solido tra `from` e `to` (M-42).
    PaintTexture {
        child: NodeId,
        kind: u8,
        scale: f64,
        seed: i64,
        from: u32,
        to: u32,
    },
    /// Suddivisione conforme degli spigoli piu' lunghi di `max_edge` mm: geometricamente
    /// un'identita'. M-31a.
    Refine {
        child: NodeId,
        max_edge: f64,
    },
    /// Smoothing dei vertici (M-31b): `iterations` passate con peso `lambda`; `taubin` 1 =
    /// passo di compensazione con `mu < 0` (non rimpicciolisce), 0 = Laplaciano puro.
    /// Con `preserve_edges` = 1 i vertici su spigoli con angolo diedro > `angle` (rad) e sui
    /// bordi aperti restano fermi. Nell'hash solo se `preserve_edges != 0`.
    Smooth {
        child: NodeId,
        iterations: u32,
        lambda: f64,
        taubin: u8,
        #[serde(default)]
        preserve_edges: u8,
        #[serde(default = "default_smooth_angle")]
        angle: f64,
    },
    /// Semplificazione per edge-collapse con quadriche, errore massimo `tolerance` mm (M-31b).
    Simplify {
        child: NodeId,
        tolerance: f64,
    },
    /// Campo SDF: sfera di raggio `r` in mm centrata nell'origine.
    FSphere {
        r: f64,
    },
    /// Booleana liscia fra campi (M-48b): `op` 0 intersezione, 1 differenza (a \ b); `k` in mm.
    FSmoothBool {
        a: NodeId,
        b: NodeId,
        k: f64,
        op: u8,
    },
    /// Campo di rumore (M-48d), illimitato. `kind` 0: valore, `a * noise(p / scale) - b`;
    /// 1: Worley, `scale * F1(p / scale) - a` (`b` = 0). `seed` obbligatorio.
    FNoise {
        kind: u8,
        scale: f64,
        seed: i64,
        a: f64,
        b: f64,
    },
    /// Primitiva di campo (M-48a). `kind`: 0 box, 1 cilindro, 2 toro, 3 capsula, 4 piano.
    /// `axis` 0..2 (x, y, z) per cilindro e toro; i parametri non usati sono a 0.
    FPrim {
        kind: u8,
        axis: u8,
        p: [f64; 7],
    },
    /// Colore `0xRRGGBBAA` (alpha > 0) su un campo: stessa distanza del figlio, il valore e'
    /// l'id di regione dei triangoli generati dal meshing (M-52).
    FPaint {
        child: NodeId,
        rgba: u32,
    },
    /// Colore `0xRRGGBBAA` solo dove il campo `region` e' <= 0 (M-42a): stessa distanza del
    /// figlio, la geometria non cambia. L'ultimo `paint_where` (il piu' esterno) vince.
    FPaintWhere {
        child: NodeId,
        region: NodeId,
        rgba: u32,
    },
    /// Proiezione di una `Shape2` lungo un `Frame` (origin, x, y, z) su un campo entro `depth` (M-52d).
    FPaintDecal {
        child: NodeId,
        shape: NodeId,
        frame: [f64; 12],
        rgba: u32,
        depth: f64,
    },
    /// Gradiente Oklab su campo tra `from` e `to` (M-42).
    FPaintGradient {
        child: NodeId,
        p0: [f64; 3],
        p1: [f64; 3],
        axis: u8,
        use_axis: bool,
        from: u32,
        to: u32,
    },
    /// Colora un campo dove la normale SDF e' entro `cos_angle` da `dir` (M-42).
    FPaintByNormal {
        child: NodeId,
        dir: [f64; 3],
        cos_angle: f64,
        rgba: u32,
    },
    /// Colora cavita' (`convex: false`) o spigoli esposti (`convex: true`) di un campo (M-42).
    FPaintCurvature {
        child: NodeId,
        threshold: f64,
        convex: bool,
        rgba: u32,
    },
    /// Texture procedurale (`kind: 0=noise, 1=worley`) su campo tra `from` e `to` (M-42).
    FPaintTexture {
        child: NodeId,
        kind: u8,
        scale: f64,
        seed: i64,
        from: u32,
        to: u32,
    },
    /// Campo SDF traslato di `offset` mm.
    FTranslate {
        child: NodeId,
        offset: [f64; 3],
    },
    /// Campo ruotato (M-51): angoli in rad attorno a x, y, z, matrice Rz*Ry*Rx come per i solidi.
    FRotate {
        child: NodeId,
        angles: [f64; 3],
    },
    /// Campo scalato (M-51): fattori > 0 per asse.
    FScale {
        child: NodeId,
        factors: [f64; 3],
    },
    /// Unione liscia di due campi con raggio di raccordo `k` in mm (ordine dei figli significativo).
    FSmoothUnion {
        a: NodeId,
        b: NodeId,
        k: f64,
    },
    /// Solido estratto dalla superficie `campo = 0`; `cell` in mm e' la risoluzione gia' risolta.
    FToSolid {
        field: NodeId,
        cell: f64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        detail: Vec<(NodeId, f64)>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        adaptive_curvature: bool,
    },
    /// Campo di distanza con segno di un solido (mesh chiusa con normali uscenti).
    FFromSolid {
        solid: NodeId,
    },
    /// Campo spostato: `campo - delta` (delta > 0 espande, < 0 restringe), in mm.
    FOffset {
        child: NodeId,
        delta: f64,
    },
    /// Parete interna di spessore `thickness` mm: `max(d, -(d + thickness))`.
    FShell {
        child: NodeId,
        thickness: f64,
    },
    /// Reticolo gyroide (lamina) di periodo `cell` e spessore approssimato `thickness`, in mm,
    /// ristretto al campo figlio.
    FLattice {
        child: NodeId,
        cell: f64,
        thickness: f64,
        /// Famiglia TPMS (M-48c): 0 gyroide, 1 schwarz-p, 2 diamond. Nell'hash solo se != 0.
        kind: u8,
    },
    /// Campo spostato da rumore di valore (`amp` mm, lunghezza d'onda `scale` mm) con `seed`.
    FDisplace {
        child: NodeId,
        amp: f64,
        scale: f64,
        seed: i64,
    },
    /// Regione di capsule di raggio `radius` mm attorno agli spigoli vivi di `solid`:
    /// angolo fra le normali >= angolo con coseno `cos_angle`; `dir` 0 qualsiasi, 1..3 = x,y,z;
    /// `kind` 0 qualsiasi, 1 convessi, 2 concavi. M-44.
    FEdges {
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
        /// Filtro di posizione (M-44b): `(asse, min, max)`; lo spigolo deve stare interamente
        /// nell'intervallo. Nell'hash solo se presente.
        pos: Option<(u8, f64, f64)>,
        /// Box `[xmin, ymin, zmin, xmax, ymax, zmax]` (M-44c): lo spigolo deve starci
        /// interamente. Nell'hash solo se presente.
        within: Option<[f64; 6]>,
        /// Regione `faces(...)` (M-44d): lo spigolo deve avere entrambi gli estremi dentro.
        /// Nell'hash solo se presente.
        on: Option<NodeId>,
    },
    /// Cuneo di smusso di lato `c` mm sugli spigoli convessi vivi di `solid`. M-44.
    FChamfer {
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
        /// Filtro di posizione (M-44b), come in `FEdges`.
        pos: Option<(u8, f64, f64)>,
        /// Box di selezione (M-44c), come in `FEdges`.
        within: Option<[f64; 6]>,
        /// Regione `faces(...)` (M-44d), come in `FEdges`.
        on: Option<NodeId>,
    },
    /// Regione dei triangoli di `solid` con normale entro l'angolo (coseno `cos_angle`) dalla
    /// direzione `dir` (0..2 = +x,+y,+z; 3..5 = -x,-y,-z), dilatata di `radius` mm. M-44c.
    FFaces {
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        radius: f64,
    },
    /// Booleana fra campi: `op` 0 intersezione, 1 sottrazione (a \ b), 2 unione. M-44.
    FBool {
        a: NodeId,
        b: NodeId,
        op: u8,
    },
    /// Ripetizione finita di un campo lungo `axis` (0..2): `count` copie a passo `period` mm a
    /// partire dall'origine (passo negativo = verso l'asse negativo). M-48e.
    FRepeat {
        child: NodeId,
        axis: u8,
        period: f64,
        count: u32,
    },
    /// Deformazione di coordinate di un campo (M-32): `kind` 0 twist (`k` rad/mm attorno a
    /// `axis`), 1 taper (`k` = variazione di scala per mm), 2 bend (`k` rad/mm, curva verso
    /// `axis2`), 3 draft (`k` = tan(angolo), `c` = quota neutra). Vale per segno e meshing,
    /// non e' una distanza esatta.
    FWarp {
        child: NodeId,
        kind: u8,
        axis: u8,
        axis2: u8,
        k: f64,
        c: f64,
    },
    /// Free-form deformation (M-32): reticolo `n[0] x n[1] x n[2]` di punti di controllo
    /// sul box `[min, max]` (mm); `offsets` sono gli spostamenti dei punti di controllo, in
    /// ordine x piu' lento, z piu' veloce (`len = n[0] * n[1] * n[2]`). Solo dati: le funzioni
    /// utente (`warp`) sono campionate in `sloth-eval`. Valore = `child(inverse(p))`.
    FieldFfd {
        child: NodeId,
        min: [f64; 3],
        max: [f64; 3],
        n: [u32; 3],
        offsets: Vec<[f64; 3]>,
    },
    /// Posa a scheletro (M-32): ogni osso trasforma i punti vicini con peso funzione della
    /// distanza dal segmento `a`-`b`, entro `falloff` mm. Solo dati.
    FieldSkin {
        child: NodeId,
        bones: Vec<BoneData>,
        falloff: f64,
    },
    /// Specchio di un campo: tiene il semispazio `p[axis] >= offset` e lo riflette. M-48e.
    FMirror {
        child: NodeId,
        axis: u8,
        offset: f64,
        /// `false` = semispazio >= offset riflesso (default retrocompatibile), `true` = min(f(p), f(mirror(p))).
        union_both: bool,
    },
    /// Taglio planare netto di un campo (M-56).
    FClip {
        child: NodeId,
        normal: [f64; 3],
        offset: f64,
        keep_above: bool,
    },
    /// Rigonfiamento localizzato di un campo dove `mask <= 0` (M-56).
    FInflate {
        child: NodeId,
        mask: NodeId,
        amount: f64,
        falloff: f64,
    },
    /// Piega/incisione lungo la superficie `mask == 0` (M-56).
    FCrease {
        child: NodeId,
        mask: NodeId,
        depth: f64,
        width: f64,
    },
    /// Deforma un campo lungo un percorso `Path3` (M-56).
    FCurveDeform {
        child: NodeId,
        path: NodeId,
        axis: u8,
        up: [f64; 3],
    },
    /// Offset variabile lineare lungo `axis` da `r0` (a `z0`) a `r1` (a `z1`) (M-54).
    FVarOffset {
        child: NodeId,
        r0: f64,
        r1: f64,
        axis: u8,
        z0: f64,
        z1: f64,
    },
    /// Incisione di panel line lungo `path` (`Path3`) con larghezza, profondità e smusso (M-49).
    FPanelCut {
        child: NodeId,
        path: NodeId,
        width: f64,
        depth: f64,
        bevel: f64,
    },
    /// Rilievo (`engrave == false`) o incisione (`engrave == true`) di una `Shape2` tramite `Frame` (M-49).
    FEmboss {
        child: NodeId,
        shape: NodeId,
        origin: [f64; 3],
        x_axis: [f64; 3],
        y_axis: [f64; 3],
        z_axis: [f64; 3],
        depth: f64,
        engrave: bool,
    },
    /// Timbro/heightmap (griglia `w x h` di byte `0..=255`) proiettato tramite `Frame` (M-49).
    FStamp {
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
    },
    /// Heightmap 3D solida su base piana `z = 0` (M-49).
    Heightmap {
        w: u32,
        h: u32,
        pixels: Vec<u8>,
        width: f64,
        height: f64,
        depth: f64,
        base: f64,
    },
    /// Reticolo TPMS con spessore lineare da `t0` a `t1` mm fra le quote `z0` e `z1` lungo
    /// `axis` (costante fuori dall'intervallo). Nodo separato da `FLattice`: gli hash esistenti
    /// non cambiano. M-48e.
    FLatticeGrad {
        child: NodeId,
        cell: f64,
        t0: f64,
        t1: f64,
        axis: u8,
        z0: f64,
        z1: f64,
        kind: u8,
    },
    /// Regione 2D canonica (foglia; griglia intera 1e-6 mm).
    Shape2(Region),
    Union2(Vec<NodeId>),
    Intersection2(Vec<NodeId>),
    Difference2 {
        base: NodeId,
        subtract: Vec<NodeId>,
    },
    /// Offset 2D (delta in mm; positivo = espande).
    Offset2 {
        child: NodeId,
        delta: f64,
        join: u8,
        join_param: f64,
    },
    /// Percorso (foglia): polilinea campionata in mm (z = 0 se `dim` = 2). M-28.
    Path {
        dim: u8,
        closed: bool,
        points: Vec<[f64; 3]>,
    },
    /// Sweep di un profilo 2D lungo un percorso (frame a minima rotazione). M-29.
    Sweep {
        profile: NodeId,
        path: NodeId,
        twist_rad: f64,
        scale_end: [f64; 2],
    },
    /// Loft fra sezioni 2D a quote crescenti. M-29.
    Loft {
        sections: Vec<NodeId>,
        zs: Vec<f64>,
        samples: u32,
        smooth: bool,
        steps: u32,
    },
    /// Sweep con guide rail 3D (M-54).
    SweepGuide {
        profile: NodeId,
        path: NodeId,
        guide: NodeId,
        twist_rad: f64,
        scale_end: [f64; 2],
    },
    /// Loft con guide rail 3D (M-54).
    LoftGuide {
        sections: Vec<NodeId>,
        zs: Vec<f64>,
        guide: NodeId,
        samples: u32,
        smooth: bool,
        steps: u32,
    },
    /// Superficie parametrica spessorata (Coons da 4 curve o Bezier su griglia) (M-49).
    Patch {
        kind: u8,
        curves: Vec<NodeId>,
        grid: Vec<[f64; 3]>,
        rows: u32,
        cols: u32,
        thickness: f64,
        u_steps: u32,
        v_steps: u32,
    },
    /// Filettatura parametrica ISO/custom (M-49).
    Thread {
        d: f64,
        pitch: f64,
        length: f64,
        depth: f64,
        internal: bool,
        lead_in: f64,
        segments: u32,
    },
    /// Affine 2D row-major `[a, b, tx, c, d, ty]`.
    Transform2 {
        child: NodeId,
        m: [f64; 6],
    },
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
            IrOp::Box { .. }
            | IrOp::Cylinder { .. }
            | IrOp::Sphere { .. }
            | IrOp::Torus { .. }
            | IrOp::Polyhedron { .. } => {}
            IrOp::Shape2(_) => {}
            IrOp::Path { .. } => {}
            IrOp::Sweep { profile, path, .. } => {
                f(*profile);
                f(*path);
            }
            IrOp::Loft { sections, .. } => sections.iter().for_each(|&x| f(x)),
            IrOp::SweepGuide {
                profile,
                path,
                guide,
                ..
            } => {
                f(*profile);
                f(*path);
                f(*guide);
            }
            IrOp::LoftGuide {
                sections, guide, ..
            } => {
                sections.iter().for_each(|&x| f(x));
                f(*guide);
            }
            IrOp::Patch { curves, .. } => curves.iter().for_each(|&x| f(x)),
            IrOp::Thread { .. } | IrOp::Heightmap { .. } => {}
            IrOp::Union2(c) | IrOp::Intersection2(c) => c.iter().for_each(|&x| f(x)),
            IrOp::Difference2 { base, subtract } => {
                f(*base);
                subtract.iter().for_each(|&x| f(x));
            }
            IrOp::Offset2 { child, .. } | IrOp::Transform2 { child, .. } => f(*child),
            IrOp::Extrude { profile, .. } | IrOp::Revolve { profile, .. } => f(*profile),
            IrOp::Union(c) | IrOp::Intersection(c) | IrOp::Hull(c) => c.iter().for_each(|&x| f(x)),
            IrOp::Difference { base, subtract } => {
                f(*base);
                subtract.iter().for_each(|&x| f(x));
            }
            IrOp::Transform { child, .. }
            | IrOp::Chamfer { child, .. }
            | IrOp::Paint { child, .. }
            | IrOp::PaintGradient { child, .. }
            | IrOp::PaintByNormal { child, .. }
            | IrOp::PaintCurvature { child, .. }
            | IrOp::PaintTexture { child, .. }
            | IrOp::Refine { child, .. }
            | IrOp::Smooth { child, .. }
            | IrOp::Simplify { child, .. } => f(*child),
            IrOp::FSphere { .. } | IrOp::FPrim { .. } | IrOp::FNoise { .. } => {}
            IrOp::FTranslate { child, .. }
            | IrOp::FPaint { child, .. }
            | IrOp::FPaintGradient { child, .. }
            | IrOp::FPaintByNormal { child, .. }
            | IrOp::FPaintCurvature { child, .. }
            | IrOp::FPaintTexture { child, .. }
            | IrOp::FRotate { child, .. }
            | IrOp::FScale { child, .. } => f(*child),
            IrOp::FPaintWhere { child, region, .. } | IrOp::PaintWhere { child, region, .. } => {
                f(*child);
                f(*region);
            }
            IrOp::PaintDecal { child, shape, .. } | IrOp::FPaintDecal { child, shape, .. } => {
                f(*child);
                f(*shape);
            }
            IrOp::FSmoothUnion { a, b, .. } => {
                f(*a);
                f(*b);
            }
            IrOp::FToSolid { field, detail, .. } => {
                f(*field);
                for (reg, _) in detail {
                    f(*reg);
                }
            }
            IrOp::FFromSolid { solid } => f(*solid),
            IrOp::FOffset { child, .. } => f(*child),
            IrOp::FShell { child, .. } => f(*child),
            IrOp::FLattice { child, .. } => f(*child),
            IrOp::FRepeat { child, .. }
            | IrOp::FMirror { child, .. }
            | IrOp::FClip { child, .. }
            | IrOp::FVarOffset { child, .. }
            | IrOp::FStamp { child, .. }
            | IrOp::FLatticeGrad { child, .. }
            | IrOp::FWarp { child, .. }
            | IrOp::FieldFfd { child, .. }
            | IrOp::FieldSkin { child, .. } => f(*child),
            IrOp::FInflate { child, mask, .. } | IrOp::FCrease { child, mask, .. } => {
                f(*child);
                f(*mask);
            }
            IrOp::FCurveDeform { child, path, .. } | IrOp::FPanelCut { child, path, .. } => {
                f(*child);
                f(*path);
            }
            IrOp::FEmboss { child, shape, .. } => {
                f(*child);
                f(*shape);
            }
            IrOp::FDisplace { child, .. } => f(*child),
            IrOp::FEdges { solid, on, .. } | IrOp::FChamfer { solid, on, .. } => {
                f(*solid);
                if let Some(o) = on {
                    f(*o);
                }
            }
            IrOp::FFaces { solid, .. } => f(*solid),
            IrOp::FSmoothBool { a, b, .. } => {
                f(*a);
                f(*b);
            }
            IrOp::FBool { a, b, .. } => {
                f(*a);
                f(*b);
            }
        }
    }

    /// Riscrive gli id dei figli (senza toccare l'ordine, quindi senza alterare l'hash).
    pub fn map_children(&mut self, mut f: impl FnMut(NodeId) -> NodeId) {
        match self {
            IrOp::Box { .. }
            | IrOp::Cylinder { .. }
            | IrOp::Sphere { .. }
            | IrOp::Torus { .. }
            | IrOp::Polyhedron { .. } => {}
            IrOp::Shape2(_) => {}
            IrOp::Path { .. } => {}
            IrOp::Sweep { profile, path, .. } => {
                *profile = f(*profile);
                *path = f(*path);
            }
            IrOp::Loft { sections, .. } => sections.iter_mut().for_each(|x| *x = f(*x)),
            IrOp::SweepGuide {
                profile,
                path,
                guide,
                ..
            } => {
                *profile = f(*profile);
                *path = f(*path);
                *guide = f(*guide);
            }
            IrOp::LoftGuide {
                sections, guide, ..
            } => {
                sections.iter_mut().for_each(|x| *x = f(*x));
                *guide = f(*guide);
            }
            IrOp::Patch { curves, .. } => curves.iter_mut().for_each(|x| *x = f(*x)),
            IrOp::Thread { .. } | IrOp::Heightmap { .. } => {}
            IrOp::Union2(c) | IrOp::Intersection2(c) => c.iter_mut().for_each(|x| *x = f(*x)),
            IrOp::Difference2 { base, subtract } => {
                *base = f(*base);
                subtract.iter_mut().for_each(|x| *x = f(*x));
            }
            IrOp::Offset2 { child, .. } | IrOp::Transform2 { child, .. } => *child = f(*child),
            IrOp::Extrude { profile, .. } | IrOp::Revolve { profile, .. } => *profile = f(*profile),
            IrOp::Union(c) | IrOp::Intersection(c) | IrOp::Hull(c) => {
                c.iter_mut().for_each(|x| *x = f(*x))
            }
            IrOp::Difference { base, subtract } => {
                *base = f(*base);
                subtract.iter_mut().for_each(|x| *x = f(*x));
            }
            IrOp::Transform { child, .. }
            | IrOp::Chamfer { child, .. }
            | IrOp::Paint { child, .. }
            | IrOp::PaintGradient { child, .. }
            | IrOp::PaintByNormal { child, .. }
            | IrOp::PaintCurvature { child, .. }
            | IrOp::PaintTexture { child, .. }
            | IrOp::Refine { child, .. }
            | IrOp::Smooth { child, .. }
            | IrOp::Simplify { child, .. } => *child = f(*child),
            IrOp::FSphere { .. } | IrOp::FPrim { .. } | IrOp::FNoise { .. } => {}
            IrOp::FTranslate { child, .. }
            | IrOp::FPaint { child, .. }
            | IrOp::FPaintGradient { child, .. }
            | IrOp::FPaintByNormal { child, .. }
            | IrOp::FPaintCurvature { child, .. }
            | IrOp::FPaintTexture { child, .. }
            | IrOp::FRotate { child, .. }
            | IrOp::FScale { child, .. } => *child = f(*child),
            IrOp::FPaintWhere { child, region, .. } | IrOp::PaintWhere { child, region, .. } => {
                *child = f(*child);
                *region = f(*region);
            }
            IrOp::PaintDecal { child, shape, .. } | IrOp::FPaintDecal { child, shape, .. } => {
                *child = f(*child);
                *shape = f(*shape);
            }
            IrOp::FSmoothUnion { a, b, .. } => {
                *a = f(*a);
                *b = f(*b);
            }
            IrOp::FToSolid { field, detail, .. } => {
                *field = f(*field);
                for (reg, _) in detail {
                    *reg = f(*reg);
                }
            }
            IrOp::FFromSolid { solid } => *solid = f(*solid),
            IrOp::FOffset { child, .. } => *child = f(*child),
            IrOp::FShell { child, .. } => *child = f(*child),
            IrOp::FLattice { child, .. } => *child = f(*child),
            IrOp::FRepeat { child, .. }
            | IrOp::FMirror { child, .. }
            | IrOp::FClip { child, .. }
            | IrOp::FVarOffset { child, .. }
            | IrOp::FStamp { child, .. }
            | IrOp::FLatticeGrad { child, .. }
            | IrOp::FWarp { child, .. }
            | IrOp::FieldFfd { child, .. }
            | IrOp::FieldSkin { child, .. } => *child = f(*child),
            IrOp::FInflate { child, mask, .. } | IrOp::FCrease { child, mask, .. } => {
                *child = f(*child);
                *mask = f(*mask);
            }
            IrOp::FCurveDeform { child, path, .. } | IrOp::FPanelCut { child, path, .. } => {
                *child = f(*child);
                *path = f(*path);
            }
            IrOp::FEmboss { child, shape, .. } => {
                *child = f(*child);
                *shape = f(*shape);
            }
            IrOp::FDisplace { child, .. } => *child = f(*child),
            IrOp::FEdges { solid, on, .. } | IrOp::FChamfer { solid, on, .. } => {
                *solid = f(*solid);
                if let Some(o) = on {
                    *o = f(*o);
                }
            }
            IrOp::FFaces { solid, .. } => *solid = f(*solid),
            IrOp::FSmoothBool { a, b, .. } => {
                *a = f(*a);
                *b = f(*b);
            }
            IrOp::FBool { a, b, .. } => {
                *a = f(*a);
                *b = f(*b);
            }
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
            IrOp::Polyhedron {
                vertices,
                triangles,
            } => {
                let mut h = IrHasher::new("Polyhedron");
                h.update_u32(vertices.len() as u32);
                for v in vertices {
                    h.update_f64_slice(v);
                }
                h.update_u32(triangles.len() as u32);
                for t in triangles {
                    h.update_u32(t[0]);
                    h.update_u32(t[1]);
                    h.update_u32(t[2]);
                }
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

            IrOp::Smooth {
                child,
                iterations,
                lambda,
                taubin,
                preserve_edges,
                angle,
            } => {
                let mut h = IrHasher::new("Smooth");
                h.update_hash(&child_hash(*child));
                h.update_u32(*iterations);
                h.update_f64(*lambda);
                h.update_u32(u32::from(*taubin));
                // Solo se attivo: gli hash degli `smooth` esistenti restano invariati.
                if *preserve_edges != 0 {
                    h.update_u32(0x00ED_6E55);
                    h.update_f64(*angle);
                }
                h.finalize()
            }
            IrOp::Simplify { child, tolerance } => {
                let mut h = IrHasher::new("Simplify");
                h.update_hash(&child_hash(*child));
                h.update_f64(*tolerance);
                h.finalize()
            }
            IrOp::Refine { child, max_edge } => {
                let mut h = IrHasher::new("Refine");
                h.update_hash(&child_hash(*child));
                h.update_f64(*max_edge);
                h.finalize()
            }

            IrOp::Paint { child, rgba } => {
                let mut h = IrHasher::new("Paint");
                h.update_hash(&child_hash(*child));
                h.update_u32(*rgba);
                h.finalize()
            }

            IrOp::Chamfer { child, distance } => {
                let mut h = IrHasher::new("Chamfer");
                h.update_hash(&child_hash(*child));
                h.update_f64(*distance);
                h.finalize()
            }

            IrOp::FSmoothBool { a, b, k, op } => {
                let mut h = IrHasher::new("FSmoothBool");
                h.update_hash(&child_hash(*a));
                h.update_hash(&child_hash(*b));
                h.update_f64(*k);
                h.update_u32(u32::from(*op));
                h.finalize()
            }
            IrOp::FNoise {
                kind,
                scale,
                seed,
                a,
                b,
            } => {
                let mut h = IrHasher::new("FNoise");
                h.update_u32(u32::from(*kind));
                h.update_f64(*scale);
                h.update_u32((*seed as u64 & 0xFFFF_FFFF) as u32);
                h.update_u32(((*seed as u64) >> 32) as u32);
                h.update_f64(*a);
                h.update_f64(*b);
                h.finalize()
            }
            IrOp::FPrim { kind, axis, p } => {
                let mut h = IrHasher::new("FPrim");
                h.update_u32(u32::from(*kind));
                h.update_u32(u32::from(*axis));
                for v in p {
                    h.update_f64(*v);
                }
                h.finalize()
            }
            IrOp::FSphere { r } => {
                let mut h = IrHasher::new("FSphere");
                h.update_f64(*r);
                h.finalize()
            }
            IrOp::FPaintWhere {
                child,
                region,
                rgba,
            } => {
                let mut h = IrHasher::new("FPaintWhere");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*region));
                h.update_u32(*rgba);
                h.finalize()
            }
            IrOp::PaintDecal {
                child,
                shape,
                frame,
                rgba,
                depth,
            } => {
                let mut h = IrHasher::new("PaintDecal");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*shape));
                for x in frame {
                    h.update_f64(*x);
                }
                h.update_u32(*rgba);
                h.update_f64(*depth);
                h.finalize()
            }
            IrOp::FPaintDecal {
                child,
                shape,
                frame,
                rgba,
                depth,
            } => {
                let mut h = IrHasher::new("FPaintDecal");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*shape));
                for x in frame {
                    h.update_f64(*x);
                }
                h.update_u32(*rgba);
                h.update_f64(*depth);
                h.finalize()
            }
            IrOp::FPaint { child, rgba } => {
                let mut h = IrHasher::new("FPaint");
                h.update_hash(&child_hash(*child));
                h.update_u32(*rgba);
                h.finalize()
            }
            IrOp::PaintWhere {
                child,
                region,
                rgba,
            } => {
                let mut h = IrHasher::new("PaintWhere");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*region));
                h.update_u32(*rgba);
                h.finalize()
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
                let mut h = IrHasher::new("PaintGradient");
                h.update_hash(&child_hash(*child));
                for x in p0.iter().chain(p1.iter()) {
                    h.update_f64(*x);
                }
                h.update_u32(*axis as u32);
                h.update_u32(u32::from(*use_axis));
                h.update_u32(*from);
                h.update_u32(*to);
                h.finalize()
            }
            IrOp::FPaintGradient {
                child,
                p0,
                p1,
                axis,
                use_axis,
                from,
                to,
            } => {
                let mut h = IrHasher::new("FPaintGradient");
                h.update_hash(&child_hash(*child));
                for x in p0.iter().chain(p1.iter()) {
                    h.update_f64(*x);
                }
                h.update_u32(*axis as u32);
                h.update_u32(u32::from(*use_axis));
                h.update_u32(*from);
                h.update_u32(*to);
                h.finalize()
            }
            IrOp::PaintByNormal {
                child,
                dir,
                cos_angle,
                rgba,
            } => {
                let mut h = IrHasher::new("PaintByNormal");
                h.update_hash(&child_hash(*child));
                for x in dir {
                    h.update_f64(*x);
                }
                h.update_f64(*cos_angle);
                h.update_u32(*rgba);
                h.finalize()
            }
            IrOp::FPaintByNormal {
                child,
                dir,
                cos_angle,
                rgba,
            } => {
                let mut h = IrHasher::new("FPaintByNormal");
                h.update_hash(&child_hash(*child));
                for x in dir {
                    h.update_f64(*x);
                }
                h.update_f64(*cos_angle);
                h.update_u32(*rgba);
                h.finalize()
            }
            IrOp::PaintCurvature {
                child,
                threshold,
                convex,
                rgba,
            } => {
                let mut h = IrHasher::new("PaintCurvature");
                h.update_hash(&child_hash(*child));
                h.update_f64(*threshold);
                h.update_u32(u32::from(*convex));
                h.update_u32(*rgba);
                h.finalize()
            }
            IrOp::FPaintCurvature {
                child,
                threshold,
                convex,
                rgba,
            } => {
                let mut h = IrHasher::new("FPaintCurvature");
                h.update_hash(&child_hash(*child));
                h.update_f64(*threshold);
                h.update_u32(u32::from(*convex));
                h.update_u32(*rgba);
                h.finalize()
            }
            IrOp::PaintTexture {
                child,
                kind,
                scale,
                seed,
                from,
                to,
            } => {
                let mut h = IrHasher::new("PaintTexture");
                h.update_hash(&child_hash(*child));
                h.update_u32(*kind as u32);
                h.update_f64(*scale);
                h.update_i64(*seed);
                h.update_u32(*from);
                h.update_u32(*to);
                h.finalize()
            }
            IrOp::FPaintTexture {
                child,
                kind,
                scale,
                seed,
                from,
                to,
            } => {
                let mut h = IrHasher::new("FPaintTexture");
                h.update_hash(&child_hash(*child));
                h.update_u32(*kind as u32);
                h.update_f64(*scale);
                h.update_i64(*seed);
                h.update_u32(*from);
                h.update_u32(*to);
                h.finalize()
            }
            IrOp::FTranslate { child, offset } => {
                let mut h = IrHasher::new("FTranslate");
                h.update_hash(&child_hash(*child));
                for o in offset {
                    h.update_f64(*o);
                }
                h.finalize()
            }
            IrOp::FRotate { child, angles } => {
                let mut h = IrHasher::new("FRotate");
                h.update_hash(&child_hash(*child));
                for a in angles {
                    h.update_f64(*a);
                }
                h.finalize()
            }
            IrOp::FScale { child, factors } => {
                let mut h = IrHasher::new("FScale");
                h.update_hash(&child_hash(*child));
                for f in factors {
                    h.update_f64(*f);
                }
                h.finalize()
            }
            IrOp::FSmoothUnion { a, b, k } => {
                let mut h = IrHasher::new("FSmoothUnion");
                h.update_hash(&child_hash(*a));
                h.update_hash(&child_hash(*b));
                h.update_f64(*k);
                h.finalize()
            }
            IrOp::FToSolid {
                field,
                cell,
                detail,
                adaptive_curvature,
            } => {
                let mut h = IrHasher::new("FToSolid");
                h.update_hash(&child_hash(*field));
                h.update_f64(*cell);
                if !detail.is_empty() {
                    h.update_u32(detail.len() as u32);
                    for (reg, dcell) in detail {
                        h.update_hash(&child_hash(*reg));
                        h.update_f64(*dcell);
                    }
                }
                if *adaptive_curvature {
                    h.update_u32(1);
                }
                h.finalize()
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
                let mut h = IrHasher::new("FEdges");
                h.update_hash(&child_hash(*solid));
                h.update_f64(*cos_angle);
                h.update_u32(u32::from(*dir));
                h.update_u32(u32::from(*kind));
                h.update_f64(*radius);
                if let Some((axis, lo, hi)) = pos {
                    h.update_u32(u32::from(*axis));
                    h.update_f64(*lo);
                    h.update_f64(*hi);
                }
                if let Some(w) = within {
                    h.update_u32(0xF0_0D);
                    for v in w {
                        h.update_f64(*v);
                    }
                }
                if let Some(o) = on {
                    h.update_u32(0xFA_CE);
                    h.update_hash(&child_hash(*o));
                }
                h.finalize()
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
                let mut h = IrHasher::new("FChamfer");
                h.update_hash(&child_hash(*solid));
                h.update_f64(*cos_angle);
                h.update_u32(u32::from(*dir));
                h.update_f64(*c);
                if let Some((axis, lo, hi)) = pos {
                    h.update_u32(u32::from(*axis));
                    h.update_f64(*lo);
                    h.update_f64(*hi);
                }
                if let Some(w) = within {
                    h.update_u32(0xF0_0D);
                    for v in w {
                        h.update_f64(*v);
                    }
                }
                if let Some(o) = on {
                    h.update_u32(0xFA_CE);
                    h.update_hash(&child_hash(*o));
                }
                h.finalize()
            }
            IrOp::FFaces {
                solid,
                cos_angle,
                dir,
                radius,
            } => {
                let mut h = IrHasher::new("FFaces");
                h.update_hash(&child_hash(*solid));
                h.update_f64(*cos_angle);
                h.update_u32(u32::from(*dir));
                h.update_f64(*radius);
                h.finalize()
            }
            IrOp::FBool { a, b, op } => {
                let mut h = IrHasher::new("FBool");
                h.update_hash(&child_hash(*a));
                h.update_hash(&child_hash(*b));
                h.update_u32(u32::from(*op));
                h.finalize()
            }
            IrOp::FFromSolid { solid } => {
                let mut h = IrHasher::new("FFromSolid");
                h.update_hash(&child_hash(*solid));
                h.finalize()
            }
            IrOp::FOffset { child, delta } => {
                let mut h = IrHasher::new("FOffset");
                h.update_hash(&child_hash(*child));
                h.update_f64(*delta);
                h.finalize()
            }
            IrOp::FShell { child, thickness } => {
                let mut h = IrHasher::new("FShell");
                h.update_hash(&child_hash(*child));
                h.update_f64(*thickness);
                h.finalize()
            }
            IrOp::FLattice {
                child,
                cell,
                thickness,
                kind,
            } => {
                let mut h = IrHasher::new("FLattice");
                h.update_hash(&child_hash(*child));
                h.update_f64(*cell);
                h.update_f64(*thickness);
                if *kind != 0 {
                    h.update_u32(u32::from(*kind));
                }
                h.finalize()
            }
            IrOp::FDisplace {
                child,
                amp,
                scale,
                seed,
            } => {
                let mut h = IrHasher::new("FDisplace");
                h.update_hash(&child_hash(*child));
                h.update_f64(*amp);
                h.update_f64(*scale);
                h.update_i64(*seed);
                h.finalize()
            }
            IrOp::FRepeat {
                child,
                axis,
                period,
                count,
            } => {
                let mut h = IrHasher::new("FRepeat");
                h.update_hash(&child_hash(*child));
                h.update_u32(u32::from(*axis));
                h.update_f64(*period);
                h.update_u32(*count);
                h.finalize()
            }
            IrOp::FMirror {
                child,
                axis,
                offset,
                union_both,
            } => {
                let mut h = IrHasher::new("FMirror");
                h.update_hash(&child_hash(*child));
                h.update_u32(u32::from(*axis));
                h.update_f64(*offset);
                if *union_both {
                    h.update_u32(1);
                }
                h.finalize()
            }
            IrOp::FClip {
                child,
                normal,
                offset,
                keep_above,
            } => {
                let mut h = IrHasher::new("FClip");
                h.update_hash(&child_hash(*child));
                for x in normal {
                    h.update_f64(*x);
                }
                h.update_f64(*offset);
                h.update_u32(u32::from(*keep_above));
                h.finalize()
            }
            IrOp::FInflate {
                child,
                mask,
                amount,
                falloff,
            } => {
                let mut h = IrHasher::new("FInflate");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*mask));
                h.update_f64(*amount);
                h.update_f64(*falloff);
                h.finalize()
            }
            IrOp::FCrease {
                child,
                mask,
                depth,
                width,
            } => {
                let mut h = IrHasher::new("FCrease");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*mask));
                h.update_f64(*depth);
                h.update_f64(*width);
                h.finalize()
            }
            IrOp::FCurveDeform {
                child,
                path,
                axis,
                up,
            } => {
                let mut h = IrHasher::new("FCurveDeform");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*path));
                h.update_u32(u32::from(*axis));
                for c in up {
                    h.update_f64(*c);
                }
                h.finalize()
            }
            IrOp::FVarOffset {
                child,
                r0,
                r1,
                axis,
                z0,
                z1,
            } => {
                let mut h = IrHasher::new("FVarOffset");
                h.update_hash(&child_hash(*child));
                h.update_f64(*r0);
                h.update_f64(*r1);
                h.update_u32(u32::from(*axis));
                h.update_f64(*z0);
                h.update_f64(*z1);
                h.finalize()
            }
            IrOp::FPanelCut {
                child,
                path,
                width,
                depth,
                bevel,
            } => {
                let mut h = IrHasher::new("FPanelCut");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*path));
                h.update_f64(*width);
                h.update_f64(*depth);
                h.update_f64(*bevel);
                h.finalize()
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
                let mut h = IrHasher::new("FEmboss");
                h.update_hash(&child_hash(*child));
                h.update_hash(&child_hash(*shape));
                h.update_f64_slice(origin);
                h.update_f64_slice(x_axis);
                h.update_f64_slice(y_axis);
                h.update_f64_slice(z_axis);
                h.update_f64(*depth);
                h.update_u32(u32::from(*engrave));
                h.finalize()
            }
            IrOp::FStamp {
                child,
                w,
                h: hh,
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
                let mut h = IrHasher::new("FStamp");
                h.update_hash(&child_hash(*child));
                h.update_u32(*w);
                h.update_u32(*hh);
                for &px in pixels {
                    h.update_u32(u32::from(px));
                }
                h.update_f64_slice(origin);
                h.update_f64_slice(x_axis);
                h.update_f64_slice(y_axis);
                h.update_f64_slice(z_axis);
                h.update_f64(*width);
                h.update_f64(*height);
                h.update_f64(*depth);
                h.update_u32(u32::from(*tiling));
                h.finalize()
            }
            IrOp::Heightmap {
                w,
                h: hh,
                pixels,
                width,
                height,
                depth,
                base,
            } => {
                let mut h = IrHasher::new("Heightmap");
                h.update_u32(*w);
                h.update_u32(*hh);
                for &px in pixels {
                    h.update_u32(u32::from(px));
                }
                h.update_f64(*width);
                h.update_f64(*height);
                h.update_f64(*depth);
                h.update_f64(*base);
                h.finalize()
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
                let mut h = IrHasher::new("FLatticeGrad");
                h.update_hash(&child_hash(*child));
                h.update_f64(*cell);
                h.update_f64(*t0);
                h.update_f64(*t1);
                h.update_u32(u32::from(*axis));
                h.update_f64(*z0);
                h.update_f64(*z1);
                h.update_u32(u32::from(*kind));
                h.finalize()
            }
            IrOp::FWarp {
                child,
                kind,
                axis,
                axis2,
                k,
                c,
            } => {
                let mut h = IrHasher::new("FWarp");
                h.update_hash(&child_hash(*child));
                h.update_u32(u32::from(*kind));
                h.update_u32(u32::from(*axis));
                h.update_u32(u32::from(*axis2));
                h.update_f64(*k);
                h.update_f64(*c);
                h.finalize()
            }
            IrOp::FieldFfd {
                child,
                min,
                max,
                n,
                offsets,
            } => {
                let mut h = IrHasher::new("FieldFfd");
                h.update_hash(&child_hash(*child));
                h.update_f64_slice(min);
                h.update_f64_slice(max);
                h.update_u32(n[0]);
                h.update_u32(n[1]);
                h.update_u32(n[2]);
                h.update_u32(offsets.len() as u32);
                for o in offsets {
                    h.update_f64_slice(o);
                }
                h.finalize()
            }
            IrOp::FieldSkin {
                child,
                bones,
                falloff,
            } => {
                let mut h = IrHasher::new("FieldSkin");
                h.update_hash(&child_hash(*child));
                h.update_u32(bones.len() as u32);
                for b in bones {
                    h.update_f64_slice(&b.a);
                    h.update_f64_slice(&b.b);
                    h.update_f64_slice(&b.m.0);
                }
                h.update_f64(*falloff);
                h.finalize()
            }
            IrOp::Shape2(region) => {
                let mut h = IrHasher::new("Shape2");
                h.update_u32(region.rings().len() as u32);
                for ring in region.rings() {
                    h.update_u32(ring.points().len() as u32);
                    for p in ring.points() {
                        h.update_i64(p[0]);
                        h.update_i64(p[1]);
                    }
                }
                h.finalize()
            }
            IrOp::Union2(children) => {
                let mut h = IrHasher::new("Union2");
                h.update_u32(children.len() as u32);
                for &id in children {
                    h.update_hash(&child_hash(id));
                }
                h.finalize()
            }
            IrOp::Intersection2(children) => {
                let mut h = IrHasher::new("Intersection2");
                h.update_u32(children.len() as u32);
                for &id in children {
                    h.update_hash(&child_hash(id));
                }
                h.finalize()
            }
            IrOp::Difference2 { base, subtract } => {
                let mut h = IrHasher::new("Difference2");
                h.update_hash(&child_hash(*base));
                h.update_u32(subtract.len() as u32);
                for &id in subtract {
                    h.update_hash(&child_hash(id));
                }
                h.finalize()
            }
            IrOp::Offset2 {
                child,
                delta,
                join,
                join_param,
            } => {
                let mut h = IrHasher::new("Offset2");
                h.update_hash(&child_hash(*child));
                h.update_f64(*delta);
                h.update_u32(u32::from(*join));
                h.update_f64(*join_param);
                h.finalize()
            }
            IrOp::Path {
                dim,
                closed,
                points,
            } => {
                let mut h = IrHasher::new("Path");
                h.update_u32(u32::from(*dim));
                h.update_bool(*closed);
                h.update_u32(points.len() as u32);
                for p in points {
                    h.update_f64_slice(p);
                }
                h.finalize()
            }
            IrOp::Sweep {
                profile,
                path,
                twist_rad,
                scale_end,
            } => {
                let mut h = IrHasher::new("Sweep");
                h.update_hash(&child_hash(*profile));
                h.update_hash(&child_hash(*path));
                h.update_f64(*twist_rad);
                h.update_f64_slice(scale_end);
                h.finalize()
            }
            IrOp::Loft {
                sections,
                zs,
                samples,
                smooth,
                steps,
            } => {
                let mut h = IrHasher::new("Loft");
                h.update_f64(sections.len() as f64);
                for s in sections {
                    h.update_hash(&child_hash(*s));
                }
                h.update_f64_slice(zs);
                h.update_f64(*samples as f64);
                h.update_f64(if *smooth { 1.0 } else { 0.0 });
                h.update_f64(*steps as f64);
                h.finalize()
            }
            IrOp::SweepGuide {
                profile,
                path,
                guide,
                twist_rad,
                scale_end,
            } => {
                let mut h = IrHasher::new("SweepGuide");
                h.update_hash(&child_hash(*profile));
                h.update_hash(&child_hash(*path));
                h.update_hash(&child_hash(*guide));
                h.update_f64(*twist_rad);
                h.update_f64_slice(scale_end);
                h.finalize()
            }
            IrOp::LoftGuide {
                sections,
                zs,
                guide,
                samples,
                smooth,
                steps,
            } => {
                let mut h = IrHasher::new("LoftGuide");
                h.update_f64(sections.len() as f64);
                for s in sections {
                    h.update_hash(&child_hash(*s));
                }
                h.update_f64_slice(zs);
                h.update_hash(&child_hash(*guide));
                h.update_f64(*samples as f64);
                h.update_f64(if *smooth { 1.0 } else { 0.0 });
                h.update_f64(*steps as f64);
                h.finalize()
            }
            IrOp::Transform2 { child, m } => {
                let mut h = IrHasher::new("Transform2");
                h.update_hash(&child_hash(*child));
                h.update_f64_slice(m);
                h.finalize()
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
                let mut h = IrHasher::new("Patch");
                h.update_u32(u32::from(*kind));
                h.update_u32(curves.len() as u32);
                for c in curves {
                    h.update_hash(&child_hash(*c));
                }
                h.update_u32(*rows);
                h.update_u32(*cols);
                for p in grid {
                    h.update_f64_slice(p);
                }
                h.update_f64(*thickness);
                h.update_u32(*u_steps);
                h.update_u32(*v_steps);
                h.finalize()
            }
            IrOp::Thread {
                d,
                pitch,
                length,
                depth,
                internal,
                lead_in,
                segments,
            } => {
                let mut h = IrHasher::new("Thread");
                h.update_f64(*d);
                h.update_f64(*pitch);
                h.update_f64(*length);
                h.update_f64(*depth);
                h.update_u32(u32::from(*internal));
                h.update_f64(*lead_in);
                h.update_u32(*segments);
                h.finalize()
            }
        }
    }
}
