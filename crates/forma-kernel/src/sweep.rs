//! Generazione di solidi 2-manifold da regioni 2D (`Extrude` e `Revolve`, M-25 fase 2e).
//!
//! Convenzione:
//! - Winding antiorario (CCW) visto dall'esterno.
//! - In `Region` gli anelli esterni sono CCW e i fori sono CW; ogni triangolo restituito da
//!   `triangulate` è CCW nel piano XY.
//! - Condividendo gli stessi indici vertice tra pareti e coperchi, la mesh risultante è
//!   strutturalmente chiusa e 2-manifold (`Mesh::check_manifold()`).

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};
use forma_geom2::triangulate::triangulate;
use forma_geom2::{GRID, IPoint, Region};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Soglia minima di scala per evitare mesh degeneri.
const MIN_SCALE: f64 = 1e-6;

struct IndexedRegion {
    /// Punti unici della regione (in coordinate di griglia `IPoint`), uno per ogni vertice degli anelli.
    points: Vec<IPoint>,
    /// Anelli come sequenze di indici in `points` (esterni CCW, fori CW).
    rings: Vec<Vec<u32>>,
    /// Triangoli della regione triangolata (CCW), con indici in `points`.
    triangles: Vec<[u32; 3]>,
}

fn index_region(region: &Region) -> Result<IndexedRegion, KernelError> {
    if region.is_empty() {
        return Err(KernelError::InvalidDimensions(
            "cannot sweep an empty 2D region",
        ));
    }
    region.validate().map_err(|_| {
        KernelError::InvalidDimensions("2D profile is self-intersecting or invalid")
    })?;

    let mut points: Vec<IPoint> = Vec::new();
    let mut point_to_idx: HashMap<IPoint, u32> = HashMap::new();
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(region.rings().len());

    for ring in region.rings() {
        let mut ring_indices = Vec::with_capacity(ring.points().len());
        for &pt in ring.points() {
            let idx = if let Some(&existing) = point_to_idx.get(&pt) {
                existing
            } else {
                let new_idx = points.len() as u32;
                points.push(pt);
                point_to_idx.insert(pt, new_idx);
                new_idx
            };
            ring_indices.push(idx);
        }
        rings.push(ring_indices);
    }

    let raw_tris = triangulate(region)
        .map_err(|_| KernelError::InvalidDimensions("2D profile triangulation failed"))?;
    if raw_tris.is_empty() {
        return Err(KernelError::InvalidDimensions(
            "2D profile produced no triangles",
        ));
    }

    let mut triangles = Vec::with_capacity(raw_tris.len());
    for [p0, p1, p2] in raw_tris {
        let i0 = *point_to_idx.get(&p0).ok_or(KernelError::InvalidDimensions(
            "triangulation vertex mismatch",
        ))?;
        let i1 = *point_to_idx.get(&p1).ok_or(KernelError::InvalidDimensions(
            "triangulation vertex mismatch",
        ))?;
        let i2 = *point_to_idx.get(&p2).ok_or(KernelError::InvalidDimensions(
            "triangulation vertex mismatch",
        ))?;
        triangles.push([i0, i1, i2]);
    }

    Ok(IndexedRegion {
        points,
        rings,
        triangles,
    })
}

pub(crate) fn extrude_steps(twist_rad: f64, _scale_top: [f64; 2]) -> usize {
    if twist_rad.abs() > 1e-9 {
        // Circa 1 strato ogni 10 gradi di torsione
        ((twist_rad.abs() / (PI / 18.0)).ceil() as usize).max(2)
    } else {
        1
    }
}

pub(crate) fn extrude_point(
    pt: IPoint,
    height: f64,
    twist_rad: f64,
    scale_top: [f64; 2],
    t: f64,
) -> Vec3 {
    let x0 = pt[0] as f64 / GRID;
    let y0 = pt[1] as f64 / GRID;
    let sx = 1.0 + (scale_top[0] - 1.0) * t;
    let sy = 1.0 + (scale_top[1] - 1.0) * t;
    let x = x0 * sx;
    let y = y0 * sy;
    let angle = twist_rad * t;
    let (s, c) = angle.sin_cos();
    Vec3::new(x * c - y * s, x * s + y * c, height * t)
}

/// Estrude una regione 2D lungo +Z da `z = 0` a `z = height`, con eventuali `twist_rad` e `scale_top`.
pub fn extrude_region(
    region: &Region,
    height: f64,
    twist_rad: f64,
    scale_top: [f64; 2],
) -> Result<Mesh, KernelError> {
    if !height.is_finite()
        || height <= 0.0
        || !twist_rad.is_finite()
        || !scale_top[0].is_finite()
        || !scale_top[1].is_finite()
        || scale_top[0] < MIN_SCALE
        || scale_top[1] < MIN_SCALE
    {
        return Err(KernelError::InvalidDimensions(
            "extrude requires height > 0 and positive finite scale",
        ));
    }

    let indexed = index_region(region)?;
    let n_pts = indexed.points.len();
    let steps = extrude_steps(twist_rad, scale_top);
    let n_layers = steps + 1;

    let mut vertices = Vec::with_capacity(n_pts * n_layers);
    for layer in 0..n_layers {
        let t = layer as f64 / steps as f64;
        for &pt in &indexed.points {
            vertices.push(extrude_point(pt, height, twist_rad, scale_top, t));
        }
    }

    let cap_tris = indexed.triangles.len() * 2;
    let wall_edges: usize = indexed.rings.iter().map(Vec::len).sum();
    let mut triangles = Vec::with_capacity(cap_tris + wall_edges * steps * 2);

    // Coperchio inferiore (z = 0): normale verso -Z => winding invertito [a, c, b]
    for &[a, b, c] in &indexed.triangles {
        triangles.push([a, c, b]);
    }

    // Coperchio superiore (z = height): normale verso +Z => winding originale [a, b, c]
    let top_offset = (steps * n_pts) as u32;
    for &[a, b, c] in &indexed.triangles {
        triangles.push([top_offset + a, top_offset + b, top_offset + c]);
    }

    // Pareti laterali: per ogni strato e per ogni spigolo (a, b) degli anelli
    for layer in 0..steps {
        let base0 = (layer * n_pts) as u32;
        let base1 = ((layer + 1) * n_pts) as u32;
        for ring in &indexed.rings {
            let m = ring.len();
            for i in 0..m {
                let a = ring[i];
                let b = ring[(i + 1) % m];
                let a0 = base0 + a;
                let b0 = base0 + b;
                let b1 = base1 + b;
                let a1 = base1 + a;
                triangles.push([a0, b0, b1]);
                triangles.push([a0, b1, a1]);
            }
        }
    }

    let mesh = Mesh::new(vertices, triangles);
    let chk = mesh.check_manifold();
    if !chk.is_closed_manifold {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}

pub(crate) fn revolve_steps(angle_rad: f64, segments: u32) -> usize {
    let base = segments.max(3) as f64;
    ((base * (angle_rad / TAU)).ceil() as usize).max(3)
}

pub(crate) fn revolve_point(pt: IPoint, theta: f64) -> Vec3 {
    let r = pt[0] as f64 / GRID;
    let z = pt[1] as f64 / GRID;
    let (s, c) = theta.sin_cos();
    Vec3::new(r * c, r * s, z)
}

/// Rivolve una regione 2D (piano `(r, z)` con `r >= 0`) attorno all'asse Z di `angle_rad`.
pub fn revolve_region(region: &Region, angle_rad: f64, segments: u32) -> Result<Mesh, KernelError> {
    if !angle_rad.is_finite() || angle_rad <= 0.0 || angle_rad > TAU + 1e-9 {
        return Err(KernelError::InvalidDimensions(
            "revolve angle must be in (0, 2*PI]",
        ));
    }
    let angle = angle_rad.min(TAU);
    let is_full_turn = (TAU - angle).abs() <= 1e-9;

    let indexed = index_region(region)?;
    for &pt in &indexed.points {
        if pt[0] < 0 {
            return Err(KernelError::InvalidDimensions(
                "revolve profile must have x >= 0",
            ));
        }
    }

    let steps = revolve_steps(angle, segments);
    let n_slices = if is_full_turn { steps } else { steps + 1 };

    let mut vertices: Vec<Vec3> = Vec::new();
    // Mappa (slice, point_idx) -> vertex_idx; i punti con r == 0 sono saldati su tutte le slice
    let mut axis_vert: HashMap<usize, u32> = HashMap::new();
    let mut slice_map = vec![vec![0u32; indexed.points.len()]; n_slices];

    for (pi, &pt) in indexed.points.iter().enumerate() {
        if pt[0] == 0 {
            let v_idx = vertices.len() as u32;
            vertices.push(Vec3::new(0.0, 0.0, pt[1] as f64 / GRID));
            axis_vert.insert(pi, v_idx);
            for row in &mut slice_map {
                row[pi] = v_idx;
            }
        }
    }

    for (s, row) in slice_map.iter_mut().enumerate() {
        let theta = if is_full_turn {
            TAU * (s as f64) / (steps as f64)
        } else {
            angle * (s as f64) / (steps as f64)
        };
        for (pi, &pt) in indexed.points.iter().enumerate() {
            if !axis_vert.contains_key(&pi) {
                let v_idx = vertices.len() as u32;
                vertices.push(revolve_point(pt, theta));
                row[pi] = v_idx;
            }
        }
    }

    let mut triangles = Vec::new();

    // Superfici di rivoluzione tra slice consecutive
    for s in 0..steps {
        let s_next = if is_full_turn { (s + 1) % steps } else { s + 1 };
        for ring in &indexed.rings {
            let m = ring.len();
            for i in 0..m {
                let a = ring[i] as usize;
                let b = ring[(i + 1) % m] as usize;
                let a0 = slice_map[s][a];
                let b0 = slice_map[s][b];
                let b1 = slice_map[s_next][b];
                let a1 = slice_map[s_next][a];

                if a0 == a1 && b0 == b1 {
                    continue;
                }
                if a0 != b0 && b0 != b1 && b1 != a0 {
                    triangles.push([a0, b0, b1]);
                }
                if a0 != b1 && b1 != a1 && a1 != a0 {
                    triangles.push([a0, b1, a1]);
                }
            }
        }
    }

    // Tappi planari di inizio e fine per rivoluzione parziale (< 360°)
    if !is_full_turn {
        for &[a, b, c] in &indexed.triangles {
            let va = slice_map[0][a as usize];
            let vb = slice_map[0][b as usize];
            let vc = slice_map[0][c as usize];
            if va != vb && vb != vc && vc != va {
                triangles.push([va, vc, vb]);
            }
        }
        let last = steps;
        for &[a, b, c] in &indexed.triangles {
            let va = slice_map[last][a as usize];
            let vb = slice_map[last][b as usize];
            let vc = slice_map[last][c as usize];
            if va != vb && vb != vc && vc != va {
                triangles.push([va, vb, vc]);
            }
        }
    }

    let mesh = Mesh::new(vertices, triangles);
    let chk = mesh.check_manifold();
    if !chk.is_closed_manifold {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use forma_geom2::boolean::{BoolOp, boolean};

    fn sq(x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    #[test]
    fn extrude_square_is_closed_manifold_with_exact_volume() {
        let reg = Region::polygon(&sq(0.0, 0.0, 10.0), &[]).unwrap();
        let mesh = extrude_region(&reg, 5.0, 0.0, [1.0, 1.0]).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!((mesh.volume_mm3() - 500.0).abs() < 1e-6);
    }

    #[test]
    fn extrude_with_hole_is_closed_manifold_with_exact_volume() {
        let reg = Region::polygon(&sq(0.0, 0.0, 10.0), &[sq(3.0, 3.0, 4.0)]).unwrap();
        let mesh = extrude_region(&reg, 6.0, 0.0, [1.0, 1.0]).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!((mesh.volume_mm3() - 504.0).abs() < 1e-6);
    }

    #[test]
    fn extrude_with_island_inside_hole_is_closed_manifold() {
        let frame = Region::polygon(&sq(0.0, 0.0, 20.0), &[sq(4.0, 4.0, 12.0)]).unwrap();
        let island = Region::polygon(&sq(8.0, 8.0, 4.0), &[]).unwrap();
        let reg = boolean(BoolOp::Union, &frame, &island).unwrap();
        let mesh = extrude_region(&reg, 3.0, 0.0, [1.0, 1.0]).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!((mesh.volume_mm3() - 816.0).abs() < 1e-6);
    }

    #[test]
    fn extrude_with_twist_and_scale_is_closed_manifold() {
        let reg = Region::polygon(&sq(-5.0, -5.0, 10.0), &[sq(-2.0, -2.0, 4.0)]).unwrap();
        let mesh = extrude_region(&reg, 20.0, PI / 2.0, [0.5, 0.5]).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!(mesh.volume_mm3() > 0.0);
    }

    #[test]
    fn revolve_full_and_partial_are_closed_manifold() {
        let reg = Region::polygon(&sq(5.0, 0.0, 5.0), &[]).unwrap();
        let full = revolve_region(&reg, TAU, 128).unwrap();
        assert!(full.check_manifold().is_closed_manifold);
        let expected = 375.0 * PI;
        assert!((full.volume_mm3() - expected).abs() < 2.0);

        let half = revolve_region(&reg, PI, 128).unwrap();
        assert!(half.check_manifold().is_closed_manifold);
        assert!((half.volume_mm3() - expected * 0.5).abs() < 1.5);
    }

    #[test]
    fn revolve_touching_axis_welds_poles_cleanly() {
        let cone_prof = Region::polygon(&[[0.0, 0.0], [6.0, 0.0], [0.0, 10.0]], &[]).unwrap();
        let mesh = revolve_region(&cone_prof, TAU, 128).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!((mesh.volume_mm3() - 120.0 * PI).abs() < 1.0);
    }
}
