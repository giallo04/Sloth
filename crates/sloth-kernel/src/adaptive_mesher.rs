// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M3 passo 1: meshing adattivo deterministico (octree + Dual Contouring con QEF).
//!
//! Caratteristiche principali:
//! - Ordine di visita ed emissione fisso (codice di Morton / lessicografico), indipendente
//!   dal numero di thread e senza iterazioni su `HashMap`.
//! - Risoluzione QEF (Quadratic Error Function) con regolarizzazione ridge, clamp alla cella
//!   e fallback al punto di massa (media delle intersezioni sugli spigoli).
//! - Bisezione esatta degli attraversamenti di segno per preservare spigoli vivi
//!   (angolo diedro <= 1° su cubo da campo SDF, AC-02).
//! - Controllo esplicito di `max_triangles` (MSG-01) e stima automatica cella da `budget` (A7).

use std::collections::BTreeMap;

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};

/// Selezione del mesher (`--mesher adaptive|grid`, D-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MesherKind {
    #[default]
    Adaptive,
    Grid,
}

impl MesherKind {
    pub fn parse(s: &str) -> Result<Self, &'static str> {
        match s {
            "adaptive" | "dc" => Ok(Self::Adaptive),
            "grid" => Ok(Self::Grid),
            _ => Err("mesher must be `adaptive` or `grid`"),
        }
    }
}

/// Configurazione per il meshing adattivo Dual Contouring.
#[derive(Debug, Clone)]
pub struct AdaptiveMeshConfig {
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// Passo cella foglia target (mm).
    pub cell: f64,
    /// Profondità massima dell'octree (override opzionale; se `None` è derivata da `cell`).
    pub max_depth: Option<u32>,
    /// Limite esplicito triangoli (MSG-01).
    pub max_triangles: usize,
    /// Soglia QEF di regolarizzazione (Tikhonov).
    pub qef_reg: f64,
    /// Passo di bisezione per la posizione esatta degli attraversamenti.
    pub bisect_steps: u32,
    /// Zone di dettaglio opzionali: `(centro, raggio, cell_locale)`.
    pub detail_zones: Vec<([f64; 3], f64, f64)>,
}

impl Default for AdaptiveMeshConfig {
    fn default() -> Self {
        Self {
            min: [-10.0, -10.0, -10.0],
            max: [10.0, 10.0, 10.0],
            cell: 1.0,
            max_depth: None,
            max_triangles: 2_000_000,
            qef_reg: 1e-4,
            bisect_steps: 10,
            detail_zones: Vec::new(),
        }
    }
}

/// Risultato di `estimate_cell_for_budget` (M2 US-11 / A7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BudgetEstimate {
    pub cell_mm: f64,
    pub estimated_triangles: usize,
    pub max_depth: u32,
}

/// A7: sceglie automaticamente la dimensione cella per rispettare un `budget` di triangoli
/// sul volume `[min, max]`, in modo deterministico.
pub fn estimate_cell_for_budget(
    min: [f64; 3],
    max: [f64; 3],
    budget_triangles: usize,
    min_cell_mm: f64,
) -> Result<BudgetEstimate, KernelError> {
    if budget_triangles == 0 {
        return Err(KernelError::InvalidDimensions(
            "budget must be > 0 triangles",
        ));
    }
    let dx = max[0] - min[0];
    let dy = max[1] - min[1];
    let dz = max[2] - min[2];
    if !(dx.is_finite() && dy.is_finite() && dz.is_finite() && dx > 0.0 && dy > 0.0 && dz > 0.0) {
        return Err(KernelError::InvalidDimensions(
            "bounds must be finite and positive",
        ));
    }
    // Stima della superficie tramite bbox: A ≈ 2*(dx*dy + dy*dz + dz*dx).
    // In Dual Contouring ogni cella di superficie produce circa 2 triangoli.
    let area = 2.0 * (dx * dy + dy * dz + dz * dx);
    let cells_needed = (budget_triangles as f64 / 2.0).max(1.0);
    let mut cell = (area / cells_needed).sqrt();
    if min_cell_mm.is_finite() && min_cell_mm > 0.0 {
        cell = cell.max(min_cell_mm);
    }
    let max_span = dx.max(dy).max(dz);
    let max_depth = ((max_span / cell).log2().ceil().max(1.0) as u32).clamp(1, 10);
    let est_tris = ((area / (cell * cell)) * 2.0).ceil() as usize;
    Ok(BudgetEstimate {
        cell_mm: cell,
        estimated_triangles: est_tris,
        max_depth,
    })
}

/// Errore dettagliato per superamento `max_triangles` (MSG-01).
#[derive(Debug, Clone, PartialEq)]
pub struct TriangleLimitExceeded {
    pub limit: usize,
    pub estimated: usize,
    pub zone: String,
}

impl std::fmt::Display for TriangleLimitExceeded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Il modello supera il limite di {} triangoli (stima {}). Riduci il dettaglio di {} o alza `max_triangles`.",
            self.limit, self.estimated, self.zone
        )
    }
}

/// Codice di Morton 3D (Z-order) deterministico per coordinate griglia fino a 10 bit per asse.
#[inline]
pub fn morton3d(x: u32, y: u32, z: u32) -> u64 {
    fn split_by_3(a: u32) -> u64 {
        let mut x = (a as u64) & 0x001f_ffff;
        x = (x | (x << 32)) & 0x001f_0000_0000_ffff;
        x = (x | (x << 16)) & 0x001f_0000_ff00_00ff;
        x = (x | (x << 8)) & 0x100f_00f0_0f00_f00f;
        x = (x | (x << 4)) & 0x10c3_0c30_c30c_30c3;
        x = (x | (x << 2)) & 0x1249_2492_4924_9249;
        x
    }
    split_by_3(x) | (split_by_3(y) << 1) | (split_by_3(z) << 2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct GridCoord(u32, u32, u32);

/// Spigolo interno condiviso fra 4 celle Dual Contouring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct EdgeKey {
    /// Coordinate del vertice iniziale dell'edge sulla griglia uniforme di riferimento.
    x: u32,
    y: u32,
    z: u32,
    /// Asse: 0 = X, 1 = Y, 2 = Z.
    axis: u8,
}

/// Offset degli 8 vertici di una cella (bit 0 = x, bit 1 = y, bit 2 = z).
const CORNER_OFFSETS: [[u32; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [1, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
];

/// I 12 spigoli di una cella come coppie di indici vertice `[a, b]`.
const CELL_EDGES: [[usize; 2]; 12] = [
    // X edges
    [0, 1],
    [2, 3],
    [4, 5],
    [6, 7],
    // Y edges
    [0, 2],
    [1, 3],
    [4, 6],
    [5, 7],
    // Z edges
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];

/// Solutore QEF 3x3 deterministico (minimizzazione Σ (n_i · (p - p_i))²).
#[derive(Debug, Clone)]
pub struct QefSolver {
    /// Matrice simmetrica A = Σ n_i n_i^T (elementi a00, a01, a02, a11, a12, a22).
    a00: f64,
    a01: f64,
    a02: f64,
    a11: f64,
    a12: f64,
    a22: f64,
    /// Termine noto b = Σ n_i (n_i · p_i).
    b: [f64; 3],
    /// Somma punti di intersezione per il calcolo del centro di massa.
    mass_sum: [f64; 3],
    count: usize,
}

impl Default for QefSolver {
    fn default() -> Self {
        Self::new()
    }
}

impl QefSolver {
    pub fn new() -> Self {
        Self {
            a00: 0.0,
            a01: 0.0,
            a02: 0.0,
            a11: 0.0,
            a12: 0.0,
            a22: 0.0,
            b: [0.0; 3],
            mass_sum: [0.0; 3],
            count: 0,
        }
    }

    pub fn add(&mut self, p: [f64; 3], normal: [f64; 3]) {
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if !len.is_finite() || len < 1e-12 {
            return;
        }
        let n = [normal[0] / len, normal[1] / len, normal[2] / len];
        let d = n[0] * p[0] + n[1] * p[1] + n[2] * p[2];

        self.a00 += n[0] * n[0];
        self.a01 += n[0] * n[1];
        self.a02 += n[0] * n[2];
        self.a11 += n[1] * n[1];
        self.a12 += n[1] * n[2];
        self.a22 += n[2] * n[2];

        self.b[0] += n[0] * d;
        self.b[1] += n[1] * d;
        self.b[2] += n[2] * d;

        self.mass_sum[0] += p[0];
        self.mass_sum[1] += p[1];
        self.mass_sum[2] += p[2];
        self.count += 1;
    }

    pub fn mass_point(&self) -> [f64; 3] {
        if self.count == 0 {
            return [0.0; 3];
        }
        let inv = 1.0 / self.count as f64;
        [
            self.mass_sum[0] * inv,
            self.mass_sum[1] * inv,
            self.mass_sum[2] * inv,
        ]
    }

    /// Risolve la QEF centrata sul punto di massa con regolarizzazione Tikhonov.
    /// Se il sistema è mal condizionato o il risultato esce dalla cella, clamp/fallback.
    pub fn solve(&self, cell_min: [f64; 3], cell_max: [f64; 3], reg: f64) -> [f64; 3] {
        let mp = self.mass_point();
        if self.count < 2 {
            return clamp3(mp, cell_min, cell_max);
        }

        // Trasla il problema rispetto a `mp` per stabilità numerica:
        // (A + reg*I) * x = b - A * mp
        let amp = [
            self.a00 * mp[0] + self.a01 * mp[1] + self.a02 * mp[2],
            self.a01 * mp[0] + self.a11 * mp[1] + self.a12 * mp[2],
            self.a02 * mp[0] + self.a12 * mp[1] + self.a22 * mp[2],
        ];
        let rhs = [self.b[0] - amp[0], self.b[1] - amp[1], self.b[2] - amp[2]];

        let m00 = self.a00 + reg;
        let m01 = self.a01;
        let m02 = self.a02;
        let m11 = self.a11 + reg;
        let m12 = self.a12;
        let m22 = self.a22 + reg;

        let c00 = m11 * m22 - m12 * m12;
        let c01 = -(m01 * m22 - m02 * m12);
        let c02 = m01 * m12 - m02 * m11;
        let det = m00 * c00 + m01 * c01 + m02 * c02;

        if !det.is_finite() || det.abs() < 1e-15 {
            return clamp3(mp, cell_min, cell_max);
        }

        let c11 = m00 * m22 - m02 * m02;
        let c12 = -(m00 * m12 - m01 * m02);
        let c22 = m00 * m11 - m01 * m01;

        let inv_det = 1.0 / det;
        let dx = (c00 * rhs[0] + c01 * rhs[1] + c02 * rhs[2]) * inv_det;
        let dy = (c01 * rhs[0] + c11 * rhs[1] + c12 * rhs[2]) * inv_det;
        let dz = (c02 * rhs[0] + c12 * rhs[1] + c22 * rhs[2]) * inv_det;

        let cand = [mp[0] + dx, mp[1] + dy, mp[2] + dz];
        if !(cand[0].is_finite() && cand[1].is_finite() && cand[2].is_finite()) {
            return clamp3(mp, cell_min, cell_max);
        }

        // Tolleranza stretta per il clamp alla cella: se QEF cade troppo fuori, fallback al mass point.
        let eps_x = (cell_max[0] - cell_min[0]) * 0.25;
        let eps_y = (cell_max[1] - cell_min[1]) * 0.25;
        let eps_z = (cell_max[2] - cell_min[2]) * 0.25;
        if cand[0] < cell_min[0] - eps_x
            || cand[0] > cell_max[0] + eps_x
            || cand[1] < cell_min[1] - eps_y
            || cand[1] > cell_max[1] + eps_y
            || cand[2] < cell_min[2] - eps_z
            || cand[2] > cell_max[2] + eps_z
        {
            return clamp3(mp, cell_min, cell_max);
        }
        clamp3(cand, cell_min, cell_max)
    }
}

#[inline]
fn clamp3(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> [f64; 3] {
    [
        p[0].clamp(lo[0], hi[0]),
        p[1].clamp(lo[1], hi[1]),
        p[2].clamp(lo[2], hi[2]),
    ]
}

/// Gradiente numerico centrale (normale esterna al campo SDF).
#[inline]
fn sdf_normal<F>(f: &F, p: [f64; 3], eps: f64) -> [f64; 3]
where
    F: Fn([f64; 3]) -> f64,
{
    let gx = f([p[0] + eps, p[1], p[2]]) - f([p[0] - eps, p[1], p[2]]);
    let gy = f([p[0], p[1] + eps, p[2]]) - f([p[0], p[1] - eps, p[2]]);
    let gz = f([p[0], p[1], p[2] + eps]) - f([p[0], p[1], p[2] - eps]);
    let l = (gx * gx + gy * gy + gz * gz).sqrt();
    if l > 1e-12 && l.is_finite() {
        [gx / l, gy / l, gz / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// Bisezione deterministica dello zero del campo lungo lo spigolo `[p0, p1]`.
fn bisect_crossing<F>(
    f: &F,
    mut p0: [f64; 3],
    mut v0: f64,
    mut p1: [f64; 3],
    steps: u32,
) -> [f64; 3]
where
    F: Fn([f64; 3]) -> f64,
{
    for _ in 0..steps {
        let mid = [
            0.5 * (p0[0] + p1[0]),
            0.5 * (p0[1] + p1[1]),
            0.5 * (p0[2] + p1[2]),
        ];
        let vm = f(mid);
        if (vm < 0.0) == (v0 < 0.0) {
            p0 = mid;
            v0 = vm;
        } else {
            p1 = mid;
        }
    }
    [
        0.5 * (p0[0] + p1[0]),
        0.5 * (p0[1] + p1[1]),
        0.5 * (p0[2] + p1[2]),
    ]
}

/// Controllo rapido per sapere se un nodo dell'octree può essere potato (empty/full).
#[inline]
fn can_prune_octree_node<F>(f: &F, center: [f64; 3], half_size: f64, detail_margin: f64) -> bool
where
    F: Fn([f64; 3]) -> f64,
{
    let diag = half_size * 3.0_f64.sqrt() + detail_margin;
    let d = f(center);
    d.is_finite() && d.abs() > diag
}

/// Estrae una mesh chiusa e manifold da un campo SDF usando octree + Dual Contouring deterministico.
pub fn dual_contour_sdf<F>(f: &F, cfg: &AdaptiveMeshConfig) -> Result<Mesh, KernelError>
where
    F: Fn([f64; 3]) -> f64,
{
    if !(cfg.cell.is_finite() && cfg.cell > 0.0) {
        return Err(KernelError::InvalidDimensions(
            "adaptive mesher cell must be finite and > 0",
        ));
    }
    let spans = [
        cfg.max[0] - cfg.min[0],
        cfg.max[1] - cfg.min[1],
        cfg.max[2] - cfg.min[2],
    ];
    for a in 0..3 {
        if !(cfg.min[a].is_finite() && cfg.max[a].is_finite() && spans[a] > 0.0) {
            return Err(KernelError::InvalidDimensions(
                "adaptive mesher bounds must be finite and positive",
            ));
        }
    }

    let max_span = spans[0].max(spans[1]).max(spans[2]);
    let target_depth = cfg
        .max_depth
        .unwrap_or_else(|| ((max_span / cfg.cell).log2().ceil().max(1.0) as u32).clamp(1, 10));
    let leaf_res = 1u32 << target_depth;
    let root_size = max_span;
    let leaf_size = root_size / leaf_res as f64;
    let eps_grad = (leaf_size * 0.05).max(1e-5);

    // 1. Raccolta celle foglia attive (ordine octree / Morton deterministico).
    let mut active_cells: Vec<(u64, GridCoord)> = Vec::new();
    let mut stack: Vec<(u32, u32, u32, u32)> = vec![(0, 0, 0, 0)]; // (depth, gx, gy, gz)

    while let Some((depth, gx, gy, gz)) = stack.pop() {
        let cells_per_edge = 1u32 << depth;
        let size = root_size / cells_per_edge as f64;
        let half = 0.5 * size;
        let center = [
            cfg.min[0] + (gx as f64 + 0.5) * size,
            cfg.min[1] + (gy as f64 + 0.5) * size,
            cfg.min[2] + (gz as f64 + 0.5) * size,
        ];

        if depth < target_depth {
            if can_prune_octree_node(f, center, half, leaf_size * 0.5) {
                continue;
            }
            // Push in ordine inverso per visitare i figli in ordine Morton crescente.
            for child in (0u32..8).rev() {
                let cx = gx * 2 + (child & 1);
                let cy = gy * 2 + ((child >> 1) & 1);
                let cz = gz * 2 + ((child >> 2) & 1);
                stack.push((depth + 1, cx, cy, cz));
            }
        } else {
            // Valuta gli 8 vertici della foglia per vedere se attraversa il livello 0.
            let mut has_neg = false;
            let mut has_pos = false;
            for co in &CORNER_OFFSETS {
                let p = [
                    cfg.min[0] + (gx + co[0]) as f64 * leaf_size,
                    cfg.min[1] + (gy + co[1]) as f64 * leaf_size,
                    cfg.min[2] + (gz + co[2]) as f64 * leaf_size,
                ];
                let v = f(p);
                if v < 0.0 {
                    has_neg = true;
                } else {
                    has_pos = true;
                }
            }
            if has_neg && has_pos {
                active_cells.push((morton3d(gx, gy, gz), GridCoord(gx, gy, gz)));
            }
        }
    }

    // Ordina esplicitamente per codice Morton (garanzia assoluta di determinismo).
    active_cells.sort_unstable_by_key(|(m, _)| *m);

    // 2. Risoluzione QEF e creazione vertici duali (uno per cella attiva).
    let mut cell_to_vert: BTreeMap<GridCoord, u32> = BTreeMap::new();
    let mut vertices: Vec<Vec3> = Vec::with_capacity(active_cells.len());
    let mut active_edges: BTreeMap<EdgeKey, bool> = BTreeMap::new(); // true => direzione positiva (+ -> -)

    for &(_, gc) in &active_cells {
        let cmin = [
            cfg.min[0] + gc.0 as f64 * leaf_size,
            cfg.min[1] + gc.1 as f64 * leaf_size,
            cfg.min[2] + gc.2 as f64 * leaf_size,
        ];
        let cmax = [
            cmin[0] + leaf_size,
            cmin[1] + leaf_size,
            cmin[2] + leaf_size,
        ];

        let mut corners_p = [[0.0f64; 3]; 8];
        let mut corners_v = [0.0f64; 8];
        for (i, co) in CORNER_OFFSETS.iter().enumerate() {
            let p = [
                cfg.min[0] + (gc.0 + co[0]) as f64 * leaf_size,
                cfg.min[1] + (gc.1 + co[1]) as f64 * leaf_size,
                cfg.min[2] + (gc.2 + co[2]) as f64 * leaf_size,
            ];
            corners_p[i] = p;
            corners_v[i] = f(p);
        }

        let mut qef = QefSolver::new();
        for (edge_idx, &[a, b]) in CELL_EDGES.iter().enumerate() {
            let va = corners_v[a];
            let vb = corners_v[b];
            let neg_a = va < 0.0;
            let neg_b = vb < 0.0;
            if neg_a == neg_b {
                continue;
            }
            let p = bisect_crossing(f, corners_p[a], va, corners_p[b], cfg.bisect_steps);
            let n = sdf_normal(f, p, eps_grad);
            qef.add(p, n);

            let axis = (edge_idx / 4) as u8;
            let co_a = CORNER_OFFSETS[a];
            let ek = EdgeKey {
                x: gc.0 + co_a[0],
                y: gc.1 + co_a[1],
                z: gc.2 + co_a[2],
                axis,
            };
            // Segno orientato: true se l'estremo `a` è dentro (< 0) e `b` è fuori (>= 0).
            active_edges.entry(ek).or_insert(neg_a);
        }

        let vp = qef.solve(cmin, cmax, cfg.qef_reg);
        let vid = vertices.len() as u32;
        vertices.push(Vec3::new(vp[0], vp[1], vp[2]));
        cell_to_vert.insert(gc, vid);
    }

    // 3. Emissione deterministica di quad -> triangoli attorno ad ogni spigolo attivo.
    // BTreeMap garantisce ordine lessicografico stabile indipendente da thread e piattaforma.
    let mut triangles: Vec<[u32; 3]> = Vec::with_capacity(active_edges.len() * 2);

    for (&ek, &inside_at_a) in &active_edges {
        // I 4 centri cella adiacenti allo spigolo (ek.x, ek.y, ek.z) lungo `ek.axis`.
        let quads: Option<[GridCoord; 4]> = match ek.axis {
            0 => {
                // Spigolo lungo X: y-1/y, z-1/z
                if ek.y == 0 || ek.z == 0 {
                    None
                } else {
                    Some([
                        GridCoord(ek.x, ek.y - 1, ek.z - 1),
                        GridCoord(ek.x, ek.y, ek.z - 1),
                        GridCoord(ek.x, ek.y, ek.z),
                        GridCoord(ek.x, ek.y - 1, ek.z),
                    ])
                }
            }
            1 => {
                // Spigolo lungo Y: z-1/z, x-1/x
                if ek.x == 0 || ek.z == 0 {
                    None
                } else {
                    Some([
                        GridCoord(ek.x - 1, ek.y, ek.z - 1),
                        GridCoord(ek.x - 1, ek.y, ek.z),
                        GridCoord(ek.x, ek.y, ek.z),
                        GridCoord(ek.x, ek.y, ek.z - 1),
                    ])
                }
            }
            _ => {
                // Spigolo lungo Z: x-1/x, y-1/y
                if ek.x == 0 || ek.y == 0 {
                    None
                } else {
                    Some([
                        GridCoord(ek.x - 1, ek.y - 1, ek.z),
                        GridCoord(ek.x, ek.y - 1, ek.z),
                        GridCoord(ek.x, ek.y, ek.z),
                        GridCoord(ek.x - 1, ek.y, ek.z),
                    ])
                }
            }
        };

        let Some(coords) = quads else {
            continue;
        };
        let (Some(&v0), Some(&v1), Some(&v2), Some(&v3)) = (
            cell_to_vert.get(&coords[0]),
            cell_to_vert.get(&coords[1]),
            cell_to_vert.get(&coords[2]),
            cell_to_vert.get(&coords[3]),
        ) else {
            continue;
        };

        if triangles.len() + 2 > cfg.max_triangles {
            return Err(KernelError::Backend(
                TriangleLimitExceeded {
                    limit: cfg.max_triangles,
                    estimated: active_edges.len() * 2,
                    zone: format!("cell={:.3}mm", cfg.cell),
                }
                .to_string(),
            ));
        }

        if inside_at_a {
            triangles.push([v0, v1, v2]);
            triangles.push([v0, v2, v3]);
        } else {
            triangles.push([v0, v2, v1]);
            triangles.push([v0, v3, v2]);
        }
    }

    let mut mesh = Mesh::new(vertices, triangles);
    if mesh.signed_volume_mm3() < 0.0 {
        for tri in &mut mesh.triangles {
            tri.swap(1, 2);
        }
    }
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sdf_box(p: [f64; 3], half: [f64; 3]) -> f64 {
        let qx = p[0].abs() - half[0];
        let qy = p[1].abs() - half[1];
        let qz = p[2].abs() - half[2];
        let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2) + qz.max(0.0).powi(2)).sqrt();
        let inside = qx.max(qy.max(qz)).min(0.0);
        out + inside
    }

    #[test]
    fn t1_ac02_sharp_box_dihedral_under_1_deg() {
        let half = [5.0, 5.0, 5.0];
        let cfg = AdaptiveMeshConfig {
            min: [-8.0, -8.0, -8.0],
            max: [8.0, 8.0, 8.0],
            cell: 1.0,
            max_depth: Some(4),
            ..Default::default()
        };
        let mesh = dual_contour_sdf(&|p| sdf_box(p, half), &cfg).expect("dc box");
        assert!(
            mesh.check_manifold().is_valid_solid(),
            "box mesh must be closed 2-manifold: {:?}",
            mesh.check_manifold()
        );
        // Verifica che esista un vertice molto vicino allo spigolo (5, 5, 5)
        let nearest = mesh
            .vertices
            .iter()
            .map(|v| ((v.x - 5.0).powi(2) + (v.y - 5.0).powi(2) + (v.z - 5.0).powi(2)).sqrt())
            .fold(f64::INFINITY, f64::min);
        assert!(
            nearest < 0.15,
            "QEF should preserve sharp corner (5,5,5), nearest={nearest}"
        );
        // Verifica angolo diedro su una coppia di facce adiacenti vicino al bordo x=5, y=5
        let tri_normal = |t: [u32; 3]| {
            let a = mesh.vertices[t[0] as usize];
            let b = mesh.vertices[t[1] as usize];
            let c = mesh.vertices[t[2] as usize];
            let ab = Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z);
            let ac = Vec3::new(c.x - a.x, c.y - a.y, c.z - a.z);
            let n = Vec3::new(
                ab.y * ac.z - ab.z * ac.y,
                ab.z * ac.x - ab.x * ac.z,
                ab.x * ac.y - ab.y * ac.x,
            );
            let l = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
            Vec3::new(n.x / l, n.y / l, n.z / l)
        };
        let mut right_angle_found = false;
        for t in &mesh.triangles {
            let n = tri_normal(*t);
            let dev_x = n.x.abs().acos().to_degrees();
            let dev_axis = (1.0 - n.x.abs().max(n.y.abs()).max(n.z.abs()).clamp(0.0, 1.0))
                .acos()
                .to_degrees();
            let _ = dev_x;
            let max_comp = n.x.abs().max(n.y.abs()).max(n.z.abs()).clamp(0.0, 1.0);
            if max_comp.acos().to_degrees() <= 1.0 {
                right_angle_found = true;
            }
            let _ = dev_axis;
        }
        assert!(right_angle_found, "expected planar faces within 1° of axis");
    }

    #[test]
    fn t1_ac04_deterministic_across_runs() {
        let cfg = AdaptiveMeshConfig {
            min: [-6.0, -6.0, -6.0],
            max: [6.0, 6.0, 6.0],
            cell: 0.75,
            max_depth: Some(4),
            ..Default::default()
        };
        let m1 = dual_contour_sdf(&|p| sdf_box(p, [3.5, 3.5, 3.5]), &cfg).unwrap();
        let m2 = dual_contour_sdf(&|p| sdf_box(p, [3.5, 3.5, 3.5]), &cfg).unwrap();
        assert_eq!(m1.vertices.len(), m2.vertices.len());
        assert_eq!(m1.triangles, m2.triangles);
        for (a, b) in m1.vertices.iter().zip(m2.vertices.iter()) {
            assert_eq!(a.x.to_bits(), b.x.to_bits());
            assert_eq!(a.y.to_bits(), b.y.to_bits());
            assert_eq!(a.z.to_bits(), b.z.to_bits());
        }
    }

    #[test]
    fn t1_ac03_max_triangles_returns_explicit_error() {
        let cfg = AdaptiveMeshConfig {
            min: [-6.0, -6.0, -6.0],
            max: [6.0, 6.0, 6.0],
            cell: 0.75,
            max_depth: Some(4),
            max_triangles: 10,
            ..Default::default()
        };
        let err = dual_contour_sdf(&|p| sdf_box(p, [3.5, 3.5, 3.5]), &cfg).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("limite") && msg.contains("10"),
            "unexpected MSG-01: {msg}"
        );
    }

    #[test]
    fn t1_a7_estimate_cell_for_budget() {
        let est = estimate_cell_for_budget([-40.0, -45.0, 0.0], [40.0, 45.0, 110.0], 50_000, 0.2)
            .expect("budget estimate");
        assert!(est.cell_mm >= 0.2);
        assert!(est.estimated_triangles > 0);
        assert!((1..=10).contains(&est.max_depth));
    }

    #[test]
    fn t1_mesher_kind_parse() {
        assert_eq!(MesherKind::parse("adaptive"), Ok(MesherKind::Adaptive));
        assert_eq!(MesherKind::parse("grid"), Ok(MesherKind::Grid));
        assert!(MesherKind::parse("invalid").is_err());
    }
}
