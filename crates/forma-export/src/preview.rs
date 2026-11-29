//! Anteprima PNG: rasterizzatore software deterministico (M-16).
//! Proiezione ortografica, z-buffer, ombreggiatura piatta; solo operazioni IEEE esatte
//! (`sqrt` incluso), quindi l'immagine e' identica fra piattaforme.
//! Quattro viste in una griglia 2x2: isometrica, fronte, alto, destra.

use crate::png::encode_png_rgb;

type V3 = [f64; 3];

const BG: [u8; 3] = [245, 245, 245];
const GRID: [u8; 3] = [208, 208, 208];
const DEFAULT_COLOR: [u8; 3] = [190, 190, 200];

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
fn views() -> [(V3, V3, V3); 4] {
    let d = norm([1.0, -1.0, 1.0]).unwrap_or([0.0, 0.0, 1.0]);
    let r = norm([-d[1], d[0], 0.0]).unwrap_or([1.0, 0.0, 0.0]);
    let u = cross(d, r);
    [
        (r, u, d),
        ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
    ]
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

/// Rende le quattro viste in una griglia 2x2 di celle `cell` x `cell` pixel.
/// `regions` e' per triangolo (0 = nessun colore); se la lunghezza non coincide e' ignorato.
/// Ritorna (larghezza, altezza, RGB).
pub fn render_views(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    regions: &[u32],
    cell: usize,
) -> (u32, u32, Vec<u8>) {
    let cell = cell.clamp(16, 2048);
    let w = cell * 2;
    let mut img = vec![0u8; w * w * 3];
    for px in img.chunks_exact_mut(3) {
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
    let scale = 0.9 * cell as f64 / (2.0 * radius);
    let light = norm([-0.35, 0.5, 0.8]).unwrap_or([0.0, 0.0, 1.0]);
    let use_regions = regions.len() == triangles.len();

    for (vi, (r, u, d)) in views().iter().enumerate() {
        let ox = (vi % 2) * cell;
        let oy = (vi / 2) * cell;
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
            let shade = (0.3 + 0.7 * dot(n, light).abs()).min(1.0);
            let base = if use_regions {
                region_color(regions[ti])
            } else {
                DEFAULT_COLOR
            };
            let col = [
                (base[0] as f64 * shade) as u8,
                (base[1] as f64 * shade) as u8,
                (base[2] as f64 * shade) as u8,
            ];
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
    (w as u32, w as u32, img)
}

/// Come `render_views`, ma codificato come PNG.
pub fn render_png(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    regions: &[u32],
    cell: usize,
) -> Vec<u8> {
    let (w, h, rgb) = render_views(vertices, triangles, regions, cell);
    encode_png_rgb(w, h, &rgb)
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
    }
}
