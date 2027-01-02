// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Anteprima PNG: rasterizzatore software deterministico (M-16, M-55).
//! Proiezione ortografica, z-buffer; solo operazioni IEEE esatte (`sqrt` incluso),
//! quindi l'immagine e' identica fra piattaforme.
//! Quattro viste in una griglia 2x2: isometrica, fronte, alto, destra.
//! M-55: ombreggiatura con normali lisce per angolo di triangolo (soglia sull'angolo
//! fra facce, gli spigoli vivi restano netti) e legenda dei colori (quadrati).

use std::collections::{BTreeMap, BTreeSet};

use crate::png::encode_png_rgb;

type V3 = [f64; 3];

const BG: [u8; 3] = [245, 245, 245];
const GRID: [u8; 3] = [208, 208, 208];
const DEFAULT_COLOR: [u8; 3] = [190, 190, 200];

/// Una vista della griglia di anteprima.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum View {
    /// Isometrica (default della prima cella).
    #[default]
    Iso,
    Front,
    Back,
    Left,
    Right,
    Top,
    /// Dal basso.
    Bottom,
    /// Vista rialzata di 35 gradi ruotata di `gradi` attorno a Z (0 = dal fronte, -y).
    Yaw(f64),
}

impl View {
    /// Nome CLI (`iso`, `front`, `back`, `left`, `right`, `top`, `bottom`).
    pub fn parse(s: &str) -> Option<View> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "iso" => View::Iso,
            "front" => View::Front,
            "back" => View::Back,
            "left" => View::Left,
            "right" => View::Right,
            "top" => View::Top,
            "bottom" => View::Bottom,
            _ => return None,
        })
    }

    /// Le quattro viste classiche, nell'ordine della griglia 2x2.
    pub fn classic() -> Vec<View> {
        vec![View::Iso, View::Front, View::Top, View::Right]
    }
}

/// Sezione: si scartano i triangoli il cui baricentro sta oltre `offset` sull'asse scelto,
/// cosi' l'interno della parte resta visibile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutaway {
    /// 0 = x, 1 = y, 2 = z.
    pub axis: usize,
    /// Quota di taglio (mm); si tiene il lato `<= offset`.
    pub offset: f64,
}

/// Opzioni di rendering. `Default` = comportamento originale (piatto, senza legenda,
/// quattro viste classiche).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PreviewOptions {
    /// Soglia in gradi fra facce adiacenti per condividere la normale; 0 = ombreggiatura piatta.
    pub smooth_deg: f64,
    /// Striscia con un quadrato per colore sotto la griglia (solo se ci sono regioni colorate).
    pub legend: bool,
    /// Viste da disegnare; vuoto = le quattro classiche. Griglia: 1 vista = 1 colonna,
    /// 2..=4 = 2 colonne, oltre = 3 colonne.
    pub views: Vec<View>,
    /// Ingrandimento rispetto all'inquadratura che contiene tutta la mesh (0 = 1.0).
    pub zoom: f64,
    /// Sezione opzionale.
    pub cutaway: Option<Cutaway>,
}

/// Richiesta completa di anteprima (usata da `sloth preview` e da `--export png`).
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewRequest {
    pub options: PreviewOptions,
    /// Lato della cella in pixel.
    pub cell: usize,
    /// Se > 0, invece della griglia produce `turntable` fotogrammi (una vista rialzata per
    /// fotogramma, angoli equidistanti su 360 gradi).
    pub turntable: u32,
}

impl Default for PreviewRequest {
    fn default() -> Self {
        Self {
            options: PreviewOptions {
                smooth_deg: 40.0,
                legend: true,
                ..PreviewOptions::default()
            },
            cell: 400,
            turntable: 0,
        }
    }
}

/// seno e coseno con sole operazioni IEEE di base (identici fra piattaforme, a differenza di
/// `f64::sin_cos` che dipende dalla libm).
fn det_sin_cos(deg: f64) -> (f64, f64) {
    let mut a = deg.to_radians();
    let two_pi = 2.0 * std::f64::consts::PI;
    if !a.is_finite() {
        return (0.0, 1.0);
    }
    while a > std::f64::consts::PI {
        a -= two_pi;
    }
    while a < -std::f64::consts::PI {
        a += two_pi;
    }
    let x2 = a * a;
    let (mut s, mut c) = (0.0, 0.0);
    let (mut ts, mut tc) = (a, 1.0);
    for k in 0..14 {
        s += ts;
        c += tc;
        let n = (2 * k + 2) as f64;
        tc *= -x2 / (n * (n - 1.0));
        ts *= -x2 / (n * (n + 1.0));
    }
    (s, c)
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V3) -> Option<V3> {
    let l = dot(a, a).sqrt();
    if l > 0.0 && l.is_finite() {
        Some([a[0] / l, a[1] / l, a[2] / l])
    } else {
        None
    }
}

/// Basi (r, u, d) destrorse: r x u = d, d punta verso l'osservatore.
fn view_basis(v: View) -> (V3, V3, V3) {
    match v {
        View::Iso => {
            let d = norm([1.0, -1.0, 1.0]).unwrap_or([0.0, 0.0, 1.0]);
            let r = norm([-d[1], d[0], 0.0]).unwrap_or([1.0, 0.0, 0.0]);
            let u = cross(d, r);
            (r, u, d)
        }
        View::Front => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
        View::Back => ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        View::Left => ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]),
        View::Right => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        View::Top => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        View::Bottom => ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]),
        View::Yaw(deg) => {
            let (sy, cy) = det_sin_cos(deg);
            // elevazione fissa di circa 35 gradi
            let (se, ce) = (0.573_576_436_351_046, 0.819_152_044_288_991_8);
            let d = norm([sy * ce, -cy * ce, se]).unwrap_or([0.0, 0.0, 1.0]);
            let r = norm([-d[1], d[0], 0.0]).unwrap_or([1.0, 0.0, 0.0]);
            let u = cross(d, r);
            (r, u, d)
        }
    }
}

/// Colonne e righe della griglia per `n` viste.
fn grid_dims(n: usize) -> (usize, usize) {
    let cols = match n {
        0 | 1 => 1,
        2..=4 => 2,
        _ => 3,
    };
    let rows = n.max(1).div_ceil(cols);
    (cols, rows)
}

fn region_color(region: u32) -> [u8; 3] {
    if region == 0 {
        DEFAULT_COLOR
    } else {
        [
            (region >> 24) as u8,
            (region >> 16) as u8,
            (region >> 8) as u8,
        ]
    }
}

/// Normali per angolo di triangolo (mondo). Somma delle normali di faccia pesate per area
/// dei triangoli che toccano lo stesso vertice (chiave quantizzata, ordine fisso) e la cui
/// normale sta entro `smooth_deg` da quella del triangolo corrente.
fn corner_normals(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    step: f64,
    smooth_deg: f64,
) -> Vec<Option<[V3; 3]>> {
    let cos_t = (smooth_deg.to_radians()).cos();
    let n = triangles.len();
    let mut raw: Vec<V3> = vec![[0.0; 3]; n];
    let mut unit: Vec<Option<V3>> = vec![None; n];
    let key = |v: &V3| -> [i64; 3] {
        [
            (v[0] / step).round() as i64,
            (v[1] / step).round() as i64,
            (v[2] / step).round() as i64,
        ]
    };
    let mut map: BTreeMap<[i64; 3], Vec<u32>> = BTreeMap::new();
    for (ti, t) in triangles.iter().enumerate() {
        let (Some(a), Some(b), Some(c)) = (
            vertices.get(t[0] as usize),
            vertices.get(t[1] as usize),
            vertices.get(t[2] as usize),
        ) else {
            continue;
        };
        let cr = cross(
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        raw[ti] = cr;
        unit[ti] = norm(cr);
        if unit[ti].is_some() {
            for v in [a, b, c] {
                map.entry(key(v)).or_default().push(ti as u32);
            }
        }
    }
    let mut out: Vec<Option<[V3; 3]>> = vec![None; n];
    for (ti, t) in triangles.iter().enumerate() {
        let Some(nt) = unit[ti] else { continue };
        let mut cn = [nt; 3];
        for (k, c) in cn.iter_mut().enumerate() {
            let v = &vertices[t[k] as usize];
            let mut sum = [0.0; 3];
            if let Some(list) = map.get(&key(v)) {
                for &j in list {
                    let j = j as usize;
                    if let Some(nj) = unit[j]
                        && dot(nj, nt) >= cos_t
                    {
                        for a in 0..3 {
                            sum[a] += raw[j][a];
                        }
                    }
                }
            }
            *c = norm(sum).unwrap_or(nt);
        }
        out[ti] = Some(cn);
    }
    out
}

/// Rende le quattro viste in una griglia 2x2 di celle `cell` x `cell` pixel
/// (ombreggiatura piatta, senza legenda: comportamento originale).
pub fn render_views(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    regions: &[u32],
    cell: usize,
) -> (u32, u32, Vec<u8>) {
    render_views_opts(
        vertices,
        triangles,
        regions,
        cell,
        &PreviewOptions::default(),
    )
}

/// Come `render_views`, con opzioni (normali lisce, legenda).
/// `regions` e' per triangolo (0 = nessun colore); se la lunghezza non coincide e' ignorato.
/// Ritorna (larghezza, altezza, RGB).
pub fn render_views_opts(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    regions: &[u32],
    cell: usize,
    opts: &PreviewOptions,
) -> (u32, u32, Vec<u8>) {
    let cell = cell.clamp(16, 2048);
    let view_list: Vec<View> = if opts.views.is_empty() {
        View::classic()
    } else {
        opts.views.iter().copied().take(12).collect()
    };
    let (cols, rows) = grid_dims(view_list.len());
    let w = cell * cols;
    let use_regions = regions.len() == triangles.len();

    let mut palette: Vec<u32> = Vec::new();
    if opts.legend && use_regions {
        let set: BTreeSet<u32> = regions.iter().copied().filter(|r| *r != 0).collect();
        palette = set.into_iter().collect();
    }
    let strip = if palette.is_empty() {
        0
    } else {
        (cell / 8).max(16)
    };
    let grid_h = cell * rows;
    let h = grid_h + strip;

    let mut img = vec![0u8; w * h * 3];
    for px in img.as_chunks_mut::<3>().0 {
        px.copy_from_slice(&BG);
    }

    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for v in vertices {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    let (center, radius) = if vertices.is_empty() {
        ([0.0; 3], 1.0)
    } else {
        let c = [
            (lo[0] + hi[0]) * 0.5,
            (lo[1] + hi[1]) * 0.5,
            (lo[2] + hi[2]) * 0.5,
        ];
        let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        let r = dot(d, d).sqrt() * 0.5;
        (c, if r > 0.0 && r.is_finite() { r } else { 1.0 })
    };
    let zoom = if opts.zoom.is_finite() && opts.zoom > 0.0 {
        opts.zoom.clamp(0.1, 20.0)
    } else {
        1.0
    };
    let scale = 0.9 * cell as f64 * zoom / (2.0 * radius);
    let light = norm([-0.35, 0.5, 0.8]).unwrap_or([0.0, 0.0, 1.0]);

    let smooth = opts.smooth_deg > 0.0 && opts.smooth_deg.is_finite();
    let corners = if smooth {
        corner_normals(
            vertices,
            triangles,
            (radius * 1e-6).max(1e-12),
            opts.smooth_deg.min(89.0),
        )
    } else {
        Vec::new()
    };

    // sezione: triangoli tenuti (baricentro dal lato `<= offset`)
    let keep: Vec<bool> = match opts.cutaway {
        None => Vec::new(),
        Some(cut) => triangles
            .iter()
            .map(|t| {
                let ax = cut.axis.min(2);
                let mut sum = 0.0;
                for &ti in t.iter().take(3) {
                    sum += vertices.get(ti as usize).map_or(0.0, |v| v[ax]);
                }
                sum / 3.0 <= cut.offset
            })
            .collect(),
    };

    for (vi, vw) in view_list.iter().enumerate() {
        let (r, u, d) = &view_basis(*vw);
        let ox = (vi % cols) * cell;
        let oy = (vi / cols) * cell;
        let pv: Vec<V3> = vertices
            .iter()
            .map(|v| {
                let p = [v[0] - center[0], v[1] - center[1], v[2] - center[2]];
                [dot(p, *r), dot(p, *u), dot(p, *d)]
            })
            .collect();
        let mut zbuf = vec![f64::NEG_INFINITY; cell * cell];
        let half = cell as f64 * 0.5;

        for (ti, t) in triangles.iter().enumerate() {
            if !keep.is_empty() && !keep[ti] {
                continue;
            }
            let (Some(a), Some(b), Some(c)) = (
                pv.get(t[0] as usize),
                pv.get(t[1] as usize),
                pv.get(t[2] as usize),
            ) else {
                continue;
            };
            let n = match norm(cross(
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            )) {
                Some(n) => n,
                None => continue,
            };
            let base = if use_regions {
                region_color(regions[ti])
            } else {
                DEFAULT_COLOR
            };
            let shade_of = |n: V3| (0.3 + 0.7 * dot(n, light).abs()).min(1.0);
            let paint = |sh: f64| {
                [
                    (base[0] as f64 * sh) as u8,
                    (base[1] as f64 * sh) as u8,
                    (base[2] as f64 * sh) as u8,
                ]
            };
            let flat_col = paint(shade_of(n));
            // normali d'angolo ruotate nella base della vista
            let cn: Option<[V3; 3]> = if smooth {
                corners.get(ti).copied().flatten().map(|cw| {
                    let rot = |w: V3| [dot(w, *r), dot(w, *u), dot(w, *d)];
                    [rot(cw[0]), rot(cw[1]), rot(cw[2])]
                })
            } else {
                None
            };
            let s = |p: &V3| [half + scale * p[0], half - scale * p[1], p[2]];
            let (p0, p1, p2) = (s(a), s(b), s(c));
            let area = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
            if area == 0.0 || !area.is_finite() {
                continue;
            }
            let minx = p0[0].min(p1[0]).min(p2[0]).floor().max(0.0) as usize;
            let maxx = (p0[0].max(p1[0]).max(p2[0]).ceil().max(0.0) as usize).min(cell - 1);
            let miny = p0[1].min(p1[1]).min(p2[1]).floor().max(0.0) as usize;
            let maxy = (p0[1].max(p1[1]).max(p2[1]).ceil().max(0.0) as usize).min(cell - 1);
            let edge = |a: &V3, b: &V3, x: f64, y: f64| {
                (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
            };
            for py in miny..=maxy {
                for px in minx..=maxx {
                    let (x, y) = (px as f64 + 0.5, py as f64 + 0.5);
                    let w0 = edge(&p1, &p2, x, y);
                    let w1 = edge(&p2, &p0, x, y);
                    let w2 = edge(&p0, &p1, x, y);
                    let inside = if area > 0.0 {
                        w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
                    } else {
                        w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
                    };
                    if !inside {
                        continue;
                    }
                    let z = (w0 * p0[2] + w1 * p1[2] + w2 * p2[2]) / area;
                    let zi = py * cell + px;
                    if z > zbuf[zi] {
                        zbuf[zi] = z;
                        let col = match &cn {
                            Some(m) => {
                                let nn = [
                                    (w0 * m[0][0] + w1 * m[1][0] + w2 * m[2][0]) / area,
                                    (w0 * m[0][1] + w1 * m[1][1] + w2 * m[2][1]) / area,
                                    (w0 * m[0][2] + w1 * m[1][2] + w2 * m[2][2]) / area,
                                ];
                                match norm(nn) {
                                    Some(nn) => paint(shade_of(nn)),
                                    None => flat_col,
                                }
                            }
                            None => flat_col,
                        };
                        let o = ((oy + py) * w + ox + px) * 3;
                        img[o..o + 3].copy_from_slice(&col);
                    }
                }
            }
        }
        // bordo di cella (solo su sfondo)
        for k in 0..cell {
            for (px, py) in [(cell - 1, k), (k, cell - 1)] {
                let o = ((oy + py) * w + ox + px) * 3;
                if img[o..o + 3] == BG {
                    img[o..o + 3].copy_from_slice(&GRID);
                }
            }
        }
    }

    // legenda: un quadrato per colore, in ordine di valore, sotto la griglia
    if strip > 0 {
        let sq = strip * 7 / 10;
        let gap = (strip - sq).max(2);
        let margin = gap;
        let top = grid_h + (strip - sq) / 2;
        for (i, reg) in palette.iter().enumerate() {
            let x0 = margin + i * (sq + gap);
            if x0 + sq > w {
                break;
            }
            let col = region_color(*reg);
            for py in top..top + sq {
                for px in x0..x0 + sq {
                    let o = (py * w + px) * 3;
                    let edge = py == top || py == top + sq - 1 || px == x0 || px == x0 + sq - 1;
                    img[o..o + 3].copy_from_slice(if edge { &GRID } else { &col });
                }
            }
        }
    }
    (w as u32, h as u32, img)
}

/// Come `render_views_opts` con le impostazioni della build (normali lisce a 40 gradi,
/// legenda dei colori), codificato come PNG.
pub fn render_png(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    regions: &[u32],
    cell: usize,
) -> Vec<u8> {
    let opts = PreviewOptions {
        smooth_deg: 40.0,
        legend: true,
        ..PreviewOptions::default()
    };
    let (w, h, rgb) = render_views_opts(vertices, triangles, regions, cell, &opts);
    encode_png_rgb(w, h, &rgb)
}

/// Fotogrammi di una rotazione completa: `frames` viste rialzate a passi uguali di
/// `360 / frames` gradi, ognuna in una cella `cell` x `cell`.
pub fn render_turntable_frames(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    regions: &[u32],
    cell: usize,
    frames: u32,
    base: &PreviewOptions,
) -> Vec<(u32, u32, Vec<u8>)> {
    let frames = frames.clamp(1, 360);
    (0..frames)
        .map(|i| {
            let mut o = base.clone();
            o.views = vec![View::Yaw(360.0 * f64::from(i) / f64::from(frames))];
            render_views_opts(vertices, triangles, regions, cell, &o)
        })
        .collect()
}

/// Esegue una [`PreviewRequest`]: restituisce `(suffisso, PNG)`. Senza turntable un solo PNG
/// con suffisso vuoto; con turntable un PNG per fotogramma, suffisso `_NNN` (da 000).
pub fn render_request(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    regions: &[u32],
    req: &PreviewRequest,
) -> Vec<(String, Vec<u8>)> {
    if req.turntable > 0 {
        render_turntable_frames(
            vertices,
            triangles,
            regions,
            req.cell,
            req.turntable,
            &req.options,
        )
        .into_iter()
        .enumerate()
        .map(|(i, (w, h, rgb))| (format!("_{i:03}"), encode_png_rgb(w, h, &rgb)))
        .collect()
    } else {
        let (w, h, rgb) = render_views_opts(vertices, triangles, regions, req.cell, &req.options);
        vec![(String::new(), encode_png_rgb(w, h, &rgb))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> (Vec<V3>, Vec<[u32; 3]>) {
        let v = vec![
            [-1.0, -1.0, -1.0],
            [1.0, -1.0, -1.0],
            [1.0, 1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
            [1.0, -1.0, 1.0],
            [1.0, 1.0, 1.0],
            [-1.0, 1.0, 1.0],
        ];
        let t = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [2, 3, 7],
            [2, 7, 6],
            [1, 2, 6],
            [1, 6, 5],
            [3, 0, 4],
            [3, 4, 7],
        ];
        (v, t)
    }

    #[test]
    fn cube_is_drawn_in_every_view_and_is_deterministic() {
        let (v, t) = cube();
        let (w, h, a) = render_views(&v, &t, &[], 64);
        assert_eq!((w, h), (128, 128));
        let (_, _, b) = render_views(&v, &t, &[], 64);
        assert_eq!(a, b);
        for (ox, oy) in [(0, 0), (64, 0), (0, 64), (64, 64)] {
            let o = ((oy + 32) * 128 + ox + 32) * 3;
            assert_ne!(a[o..o + 3], BG, "centro vuoto nella cella ({ox},{oy})");
        }
    }

    #[test]
    fn region_color_is_used() {
        let (v, t) = cube();
        let regions = vec![0xFF00_00FFu32; t.len()];
        let (_, _, img) = render_views(&v, &t, &regions, 64);
        let o = (32 * 128 + 32) * 3;
        assert!(
            img[o] > img[o + 1] + 50,
            "atteso un rosso, trovato {:?}",
            &img[o..o + 3]
        );
    }

    #[test]
    fn empty_mesh_renders_background_and_valid_png() {
        let (w, h, img) = render_views(&[], &[], &[], 32);
        assert_eq!((w, h), (64, 64));
        assert_eq!(img[..3], BG);
        let png = render_png(&[], &[], &[], 32);
        assert_eq!(&png[1..4], b"PNG");
    }

    #[test]
    fn bad_indices_and_mismatched_regions_do_not_panic() {
        let (v, mut t) = cube();
        t.push([0, 1, 99]);
        let _ = render_views(&v, &t, &[1, 2], 32);
        let o = PreviewOptions {
            smooth_deg: 40.0,
            legend: true,
            ..PreviewOptions::default()
        };
        let _ = render_views_opts(&v, &t, &[1, 2], 32, &o);
    }

    #[test]
    fn default_options_match_the_flat_renderer() {
        let (v, t) = cube();
        let a = render_views(&v, &t, &[], 64);
        let b = render_views_opts(&v, &t, &[], 64, &PreviewOptions::default());
        assert_eq!(a, b);
    }

    #[test]
    fn corner_normals_keep_sharp_edges_and_smooth_gentle_ones() {
        // cubo: facce a 90 gradi, soglia 40: ogni normale resta quella di faccia
        let (v, t) = cube();
        let cn = corner_normals(&v, &t, 1e-6, 40.0);
        for (ti, tri) in t.iter().enumerate() {
            let (a, b, c) = (v[tri[0] as usize], v[tri[1] as usize], v[tri[2] as usize]);
            let n = norm(cross(
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            ))
            .unwrap();
            for k in 0..3 {
                let m = cn[ti].unwrap()[k];
                assert!(dot(m, n) > 0.999_999, "tri {ti} corner {k}");
            }
        }
        // due triangoli a circa 16 gradi: la normale sul vertice condiviso e' mediata
        let v2 = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.2],
        ];
        let t2 = vec![[0u32, 1, 2], [1, 3, 2]];
        let cn2 = corner_normals(&v2, &t2, 1e-6, 40.0);
        let m = cn2[0].unwrap()[1]; // vertice 1 del triangolo 0
        assert!(m[0] < -0.01 && dot(m, [0.0, 0.0, 1.0]) > 0.97, "{m:?}");
        // soglia stretta: nessuna mediazione
        let cn3 = corner_normals(&v2, &t2, 1e-6, 5.0);
        assert!(dot(cn3[0].unwrap()[1], [0.0, 0.0, 1.0]) > 0.999_999);
    }

    #[test]
    fn smooth_render_is_deterministic_and_differs_from_flat() {
        let v2 = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.2],
        ];
        let t2 = vec![[0u32, 1, 2], [1, 3, 2]];
        let o = PreviewOptions {
            smooth_deg: 40.0,
            legend: false,
            ..PreviewOptions::default()
        };
        let a = render_views_opts(&v2, &t2, &[], 64, &o);
        let b = render_views_opts(&v2, &t2, &[], 64, &o);
        assert_eq!(a, b);
        assert_ne!(a.2, render_views(&v2, &t2, &[], 64).2);
    }

    #[test]
    fn legend_adds_a_strip_only_with_colors() {
        let (v, t) = cube();
        let o = PreviewOptions {
            smooth_deg: 0.0,
            legend: true,
            ..PreviewOptions::default()
        };
        let (w, h, _) = render_views_opts(&v, &t, &[], 64, &o);
        assert_eq!((w, h), (128, 128));
        let regions = vec![0xFF00_00FFu32; t.len()];
        let (w, h, img) = render_views_opts(&v, &t, &regions, 64, &o);
        assert!(h > w);
        // il centro del primo quadrato e' rosso
        let strip = 16;
        let sq = strip * 7 / 10;
        let gap = (strip - sq).max(2);
        let o2 = ((128 + (strip - sq) / 2 + sq / 2) * 128 + gap + sq / 2) * 3;
        assert_eq!(img[o2..o2 + 3], [255, 0, 0]);
    }

    fn opts_with(views: Vec<View>) -> PreviewOptions {
        PreviewOptions {
            views,
            ..PreviewOptions::default()
        }
    }

    #[test]
    fn grid_layout_follows_the_number_of_views() {
        assert_eq!(grid_dims(0), (1, 1));
        assert_eq!(grid_dims(1), (1, 1));
        assert_eq!(grid_dims(2), (2, 1));
        assert_eq!(grid_dims(4), (2, 2));
        assert_eq!(grid_dims(5), (3, 2));
        assert_eq!(grid_dims(6), (3, 2));
        assert_eq!(grid_dims(7), (3, 3));
    }

    #[test]
    fn explicit_classic_views_match_the_default() {
        let (v, t) = cube();
        let a = render_views(&v, &t, &[], 48);
        let b = render_views_opts(&v, &t, &[], 48, &opts_with(View::classic()));
        assert_eq!(a, b);
    }

    #[test]
    fn single_view_is_one_cell_and_every_view_draws_the_cube() {
        let (v, t) = cube();
        for vw in [
            View::Iso,
            View::Front,
            View::Back,
            View::Left,
            View::Right,
            View::Top,
            View::Bottom,
            View::Yaw(30.0),
        ] {
            let (w, h, img) = render_views_opts(&v, &t, &[], 48, &opts_with(vec![vw]));
            assert_eq!((w, h), (48, 48), "{vw:?}");
            let o = (24 * 48 + 24) * 3;
            assert_ne!(img[o..o + 3], BG, "{vw:?}: centro vuoto");
        }
    }

    #[test]
    fn view_bases_are_right_handed_and_orthonormal() {
        for vw in [
            View::Iso,
            View::Front,
            View::Back,
            View::Left,
            View::Right,
            View::Top,
            View::Bottom,
            View::Yaw(0.0),
            View::Yaw(123.0),
        ] {
            let (r, u, d) = view_basis(vw);
            let c = cross(r, u);
            for k in 0..3 {
                assert!((c[k] - d[k]).abs() < 1e-9, "{vw:?}: r x u != d");
            }
            assert!(dot(r, u).abs() < 1e-9 && dot(r, d).abs() < 1e-9 && dot(u, d).abs() < 1e-9);
            assert!((dot(d, d) - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn bottom_view_looks_up_from_below() {
        let (_, _, d) = view_basis(View::Bottom);
        assert_eq!(d, [0.0, 0.0, -1.0]);
        let (_, _, d) = view_basis(View::Top);
        assert_eq!(d, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn det_sin_cos_is_accurate_and_periodic() {
        for deg in [-720.0, -181.0, -90.0, 0.0, 30.0, 90.0, 179.0, 270.0, 361.0] {
            let (s, c) = det_sin_cos(deg);
            assert!((s - deg.to_radians().sin()).abs() < 1e-9, "sin {deg}");
            assert!((c - deg.to_radians().cos()).abs() < 1e-9, "cos {deg}");
        }
        assert_eq!(det_sin_cos(f64::NAN), (0.0, 1.0));
    }

    #[test]
    fn zoom_changes_the_image_and_bad_zoom_is_ignored() {
        let (v, t) = cube();
        let base = opts_with(vec![View::Front]);
        let a = render_views_opts(&v, &t, &[], 48, &base);
        let mut z = base.clone();
        z.zoom = 2.0;
        let b = render_views_opts(&v, &t, &[], 48, &z);
        assert_ne!(a.2, b.2);
        let mut bad = base.clone();
        bad.zoom = f64::NAN;
        assert_eq!(a, render_views_opts(&v, &t, &[], 48, &bad));
        bad.zoom = -3.0;
        assert_eq!(a, render_views_opts(&v, &t, &[], 48, &bad));
    }

    #[test]
    fn cutaway_removes_the_cut_side_and_is_deterministic() {
        let (v, t) = cube();
        let mut o = opts_with(vec![View::Front]);
        let full = render_views_opts(&v, &t, &[], 48, &o);
        o.cutaway = Some(Cutaway {
            axis: 0,
            offset: 0.0,
        });
        let cut = render_views_opts(&v, &t, &[], 48, &o);
        assert_ne!(full.2, cut.2);
        assert_eq!(cut, render_views_opts(&v, &t, &[], 48, &o));
        // tagliando tutto non resta che lo sfondo
        o.cutaway = Some(Cutaway {
            axis: 2,
            offset: -10.0,
        });
        let empty = render_views_opts(&v, &t, &[], 48, &o);
        assert!(
            empty
                .2
                .as_chunks::<3>()
                .0
                .iter()
                .all(|p| *p == BG || *p == GRID)
        );
    }

    #[test]
    fn turntable_gives_distinct_deterministic_frames() {
        let v = vec![
            [-1.0, -1.0, -1.0],
            [2.0, -1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
        ];
        let t = vec![[0u32, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]];
        let base = PreviewOptions::default();
        let a = render_turntable_frames(&v, &t, &[], 40, 4, &base);
        let b = render_turntable_frames(&v, &t, &[], 40, 4, &base);
        assert_eq!(a, b);
        assert_eq!(a.len(), 4);
        assert!(a.iter().all(|(w, h, _)| (*w, *h) == (40, 40)));
        assert_ne!(a[0].2, a[1].2);
        assert_ne!(a[1].2, a[2].2);
    }

    #[test]
    fn request_returns_one_png_or_one_per_frame() {
        let (v, t) = cube();
        let one = render_request(&v, &t, &[], &PreviewRequest::default());
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].0, "");
        assert_eq!(&one[0].1[1..4], b"PNG");
        let req = PreviewRequest {
            cell: 32,
            turntable: 3,
            ..PreviewRequest::default()
        };
        let many = render_request(&v, &t, &[], &req);
        assert_eq!(many.len(), 3);
        assert_eq!(many[0].0, "_000");
        assert_eq!(many[2].0, "_002");
    }

    #[test]
    fn view_names_parse() {
        assert_eq!(View::parse("Bottom"), Some(View::Bottom));
        assert_eq!(View::parse(" iso "), Some(View::Iso));
        assert_eq!(View::parse("nope"), None);
    }
}
