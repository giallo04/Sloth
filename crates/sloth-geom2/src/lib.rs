// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Strato Shape2 (M-25, fase 2a): regioni piane in forma canonica.
//!
//! Le coordinate sono quantizzate su una griglia intera di 1e-6 mm (`GRID`
//! unità per mm). Con coordinate intere il confronto, l'hash e l'ordinamento
//! sono esatti, quindi il risultato non dipende dal backend né da `--jobs`.
//!
//! Sloth canonica di una [`Region`]:
//! - anelli esterni antiorari (area con segno > 0), fori orari (< 0);
//! - ogni anello parte dal suo vertice minimo lessicografico `(x, y)`;
//! - gli anelli sono ordinati lessicograficamente.
//!
//! Questo modulo non dipende da nulla del resto del workspace.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Unità di griglia per millimetro (1e-6 mm).
pub const GRID: f64 = 1_000_000.0;

/// Valore assoluto massimo accettato per una coordinata, in mm.
/// Con `GRID` = 1e6 i prodotti incrociati restano ampiamente dentro `i128`.
pub const MAX_COORD_MM: f64 = 1.0e6;

/// Punto sulla griglia intera.
pub type IPoint = [i64; 2];

pub mod boolean;
pub mod font2d;
pub mod offset;
pub mod ops2d;
pub mod triangulate;

/// Errori di costruzione e validazione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape2Error {
    /// Meno di 3 vertici distinti.
    TooFewVertices,
    /// Coordinata NaN o infinita.
    NonFinite,
    /// Coordinata oltre `MAX_COORD_MM`.
    OutOfRange,
    /// Area nulla (vertici collineari).
    ZeroArea,
    /// Anello auto-intersecante o anelli che si toccano/incrociano.
    SelfIntersecting,
}

impl Shape2Error {
    /// Codice diagnostico associato. `E6104` è quello della specifica per
    /// `polygon` auto-intersecante; gli altri usano `E5310` (da confermare).
    pub fn code(self) -> &'static str {
        match self {
            Shape2Error::SelfIntersecting => "E6104",
            _ => "E5310",
        }
    }
}

impl fmt::Display for Shape2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Shape2Error::TooFewVertices => "polygon needs at least 3 distinct vertices",
            Shape2Error::NonFinite => "polygon has a non-finite coordinate",
            Shape2Error::OutOfRange => "polygon coordinate is out of range",
            Shape2Error::ZeroArea => "polygon has zero area",
            Shape2Error::SelfIntersecting => "polygon is self-intersecting",
        })
    }
}

impl std::error::Error for Shape2Error {}

fn quantize(v: f64) -> Result<i64, Shape2Error> {
    if !v.is_finite() {
        return Err(Shape2Error::NonFinite);
    }
    if v.abs() > MAX_COORD_MM {
        return Err(Shape2Error::OutOfRange);
    }
    Ok((v * GRID).round() as i64)
}

fn cross(o: IPoint, a: IPoint, b: IPoint) -> i128 {
    let ax = i128::from(a[0]) - i128::from(o[0]);
    let ay = i128::from(a[1]) - i128::from(o[1]);
    let bx = i128::from(b[0]) - i128::from(o[0]);
    let by = i128::from(b[1]) - i128::from(o[1]);
    ax * by - ay * bx
}

fn on_segment(a: IPoint, b: IPoint, p: IPoint) -> bool {
    p[0] >= a[0].min(b[0])
        && p[0] <= a[0].max(b[0])
        && p[1] >= a[1].min(b[1])
        && p[1] <= a[1].max(b[1])
}

/// Intersezione esatta (inclusi i contatti) tra i segmenti `ab` e `cd`.
fn segments_intersect(a: IPoint, b: IPoint, c: IPoint, d: IPoint) -> bool {
    let o1 = cross(a, b, c).signum();
    let o2 = cross(a, b, d).signum();
    let o3 = cross(c, d, a).signum();
    let o4 = cross(c, d, b).signum();
    if o1 * o2 < 0 && o3 * o4 < 0 {
        return true;
    }
    (o1 == 0 && on_segment(a, b, c))
        || (o2 == 0 && on_segment(a, b, d))
        || (o3 == 0 && on_segment(c, d, a))
        || (o4 == 0 && on_segment(c, d, b))
}

/// Anello chiuso di vertici interi (l'ultimo vertice non ripete il primo).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Ring(Vec<IPoint>);

impl Ring {
    /// Costruisce un anello da punti in mm. Quantizza, elimina i vertici
    /// consecutivi coincidenti (e la chiusura esplicita), rifiuta i degeneri.
    /// L'orientamento è quello dell'input.
    pub fn from_mm(points: &[[f64; 2]]) -> Result<Ring, Shape2Error> {
        let mut pts: Vec<IPoint> = Vec::with_capacity(points.len());
        for p in points {
            let q = [quantize(p[0])?, quantize(p[1])?];
            if pts.last() != Some(&q) {
                pts.push(q);
            }
        }
        while pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        if pts.len() < 3 {
            return Err(Shape2Error::TooFewVertices);
        }
        let ring = Ring(pts);
        if ring.signed_area2() == 0 {
            // Area netta nulla: o vertici collineari, o un anello che si
            // incrocia con aree opposte uguali (papillon simmetrico).
            let (p0, p1) = (ring.0[0], ring.0[1]);
            let collinear = ring.0.iter().all(|&q| cross(p0, p1, q) == 0);
            return Err(if collinear || ring.is_simple() {
                Shape2Error::ZeroArea
            } else {
                Shape2Error::SelfIntersecting
            });
        }
        Ok(ring)
    }

    pub fn points(&self) -> &[IPoint] {
        &self.0
    }

    /// Doppio dell'area con segno in unità di griglia^2 (> 0 se antioraria).
    pub fn signed_area2(&self) -> i128 {
        let n = self.0.len();
        let mut s: i128 = 0;
        for i in 0..n {
            let p = self.0[i];
            let q = self.0[(i + 1) % n];
            s += i128::from(p[0]) * i128::from(q[1]) - i128::from(q[0]) * i128::from(p[1]);
        }
        s
    }

    pub fn is_ccw(&self) -> bool {
        self.signed_area2() > 0
    }

    #[must_use]
    pub fn reversed(mut self) -> Ring {
        self.0.reverse();
        self
    }

    /// Porta il vertice minimo lessicografico in testa. Se il minimo compare
    /// più volte (anello non semplice) vince quello con il successore minore.
    #[must_use]
    pub fn rotated_canonical(mut self) -> Ring {
        let n = self.0.len();
        let mut best = 0usize;
        for i in 1..n {
            let (a, b) = (self.0[i], self.0[best]);
            if a < b || (a == b && self.0[(i + 1) % n] < self.0[(best + 1) % n]) {
                best = i;
            }
        }
        self.0.rotate_left(best);
        self
    }

    fn orient_as(self, ccw: bool) -> Ring {
        if self.is_ccw() == ccw {
            self
        } else {
            self.reversed()
        }
    }

    /// `true` se l'anello, preso da solo, è un poligono semplice.
    pub fn is_simple(&self) -> bool {
        let n = self.0.len();
        for i in 0..n {
            let (a, b) = (self.0[i], self.0[(i + 1) % n]);
            for j in (i + 1)..n {
                let (c, d) = (self.0[j], self.0[(j + 1) % n]);
                let adjacent = j == i + 1 || (i == 0 && j == n - 1);
                if adjacent {
                    // Gli spigoli adiacenti condividono un estremo; sono validi
                    // solo se non tornano indietro sovrapponendosi.
                    let (shared, p, q) = if j == i + 1 { (b, a, d) } else { (a, b, c) };
                    let c0 = cross(shared, p, q);
                    let dot = (i128::from(p[0]) - i128::from(shared[0]))
                        * (i128::from(q[0]) - i128::from(shared[0]))
                        + (i128::from(p[1]) - i128::from(shared[1]))
                            * (i128::from(q[1]) - i128::from(shared[1]));
                    if c0 == 0 && dot > 0 {
                        return false;
                    }
                } else if segments_intersect(a, b, c, d) {
                    return false;
                }
            }
        }
        true
    }
}

/// Regione piana: insieme di anelli in forma canonica.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Region {
    rings: Vec<Ring>,
}

impl Region {
    /// Regione vuota (valida: es. sezione di un solido fuori dal suo ingombro).
    pub fn empty() -> Region {
        Region::default()
    }

    /// Poligono con eventuali fori, punti in mm. L'orientamento in ingresso è
    /// irrilevante: gli esterni diventano antiorari e i fori orari.
    /// Non valida l'auto-intersezione: vedi [`Region::validate`].
    pub fn polygon(outer: &[[f64; 2]], holes: &[Vec<[f64; 2]>]) -> Result<Region, Shape2Error> {
        let mut rings = vec![Ring::from_mm(outer)?.orient_as(true)];
        for h in holes {
            rings.push(Ring::from_mm(h)?.orient_as(false));
        }
        Ok(Region::from_rings(rings))
    }

    /// Costruisce una regione da anelli già orientati (esterni antiorari,
    /// fori orari) e li porta in forma canonica.
    pub fn from_rings(rings: Vec<Ring>) -> Region {
        let mut rings: Vec<Ring> = rings.into_iter().map(Ring::rotated_canonical).collect();
        rings.sort();
        rings.dedup();
        Region { rings }
    }

    pub fn rings(&self) -> &[Ring] {
        &self.rings
    }

    pub fn is_empty(&self) -> bool {
        self.rings.is_empty()
    }

    /// Doppio dell'area in unità di griglia^2 (esterni meno fori).
    pub fn area2(&self) -> i128 {
        self.rings.iter().map(Ring::signed_area2).sum()
    }

    pub fn area_mm2(&self) -> f64 {
        self.area2() as f64 / (2.0 * GRID * GRID)
    }

    /// Ingombro `(min, max)` in mm, `None` se vuota.
    pub fn bbox_mm(&self) -> Option<([f64; 2], [f64; 2])> {
        let mut it = self.rings.iter().flat_map(|r| r.0.iter());
        let first = it.next()?;
        let (mut lo, mut hi) = (*first, *first);
        for p in it {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
        Some((
            [lo[0] as f64 / GRID, lo[1] as f64 / GRID],
            [hi[0] as f64 / GRID, hi[1] as f64 / GRID],
        ))
    }

    /// Verifica che ogni anello sia semplice e che anelli diversi non si
    /// tocchino né si incrocino. Tutto con aritmetica esatta.
    /// Errore `SelfIntersecting` (→ `E6104`).
    pub fn validate(&self) -> Result<(), Shape2Error> {
        for r in &self.rings {
            if !r.is_simple() {
                return Err(Shape2Error::SelfIntersecting);
            }
        }
        for (i, r1) in self.rings.iter().enumerate() {
            for r2 in &self.rings[i + 1..] {
                let (n1, n2) = (r1.0.len(), r2.0.len());
                for a in 0..n1 {
                    for b in 0..n2 {
                        if segments_intersect(
                            r1.0[a],
                            r1.0[(a + 1) % n1],
                            r2.0[b],
                            r2.0[(b + 1) % n2],
                        ) {
                            return Err(Shape2Error::SelfIntersecting);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Verifica se il punto `p` (in mm) è interno alla regione (regola even-odd su tutti gli anelli,
    /// quindi gestisce automaticamente i fori).
    pub fn contains_mm(&self, p: [f64; 2]) -> bool {
        if self.rings.is_empty() {
            return false;
        }
        let (px, py) = (p[0], p[1]);
        let mut inside = false;
        for r in &self.rings {
            let pts = &r.0;
            let n = pts.len();
            if n < 3 {
                continue;
            }
            let mut j = n - 1;
            for i in 0..n {
                let (xi, yi) = (pts[i][0] as f64 / GRID, pts[i][1] as f64 / GRID);
                let (xj, yj) = (pts[j][0] as f64 / GRID, pts[j][1] as f64 / GRID);
                let intersects =
                    ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi);
                if intersects {
                    inside = !inside;
                }
                j = i;
            }
        }
        inside
    }

    /// Distanza con segno (in mm) dal bordo della regione: `< 0` all'interno, `> 0` all'esterno.
    /// Restituisce `f64::INFINITY` se la regione è vuota.
    pub fn signed_distance_mm(&self, p: [f64; 2]) -> f64 {
        if self.rings.is_empty() {
            return f64::INFINITY;
        }
        let mut min_d2 = f64::INFINITY;
        for r in &self.rings {
            let pts = &r.0;
            let n = pts.len();
            if n < 2 {
                continue;
            }
            for i in 0..n {
                let a = pts[i];
                let b = pts[(i + 1) % n];
                let ax = a[0] as f64 / GRID;
                let ay = a[1] as f64 / GRID;
                let bx = b[0] as f64 / GRID;
                let by = b[1] as f64 / GRID;
                let dx = bx - ax;
                let dy = by - ay;
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 {
                    (((p[0] - ax) * dx + (p[1] - ay) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = ax + t * dx - p[0];
                let cy = ay + t * dy - p[1];
                let d2 = cx * cx + cy * cy;
                if d2 < min_d2 {
                    min_d2 = d2;
                }
            }
        }
        let d = min_d2.sqrt();
        if self.contains_mm(p) { -d } else { d }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(s: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [s, 0.0], [s, s], [0.0, s]]
    }

    #[test]
    fn square_area_and_bbox() {
        let r = Region::polygon(&square(10.0), &[]).unwrap();
        assert_eq!(r.area_mm2(), 100.0);
        assert_eq!(r.bbox_mm(), Some(([0.0, 0.0], [10.0, 10.0])));
        assert!(r.validate().is_ok());
    }

    #[test]
    fn orientation_and_start_vertex_are_canonical() {
        let ccw = Region::polygon(&square(10.0), &[]).unwrap();
        let mut cw = square(10.0);
        cw.reverse();
        assert_eq!(Region::polygon(&cw, &[]).unwrap(), ccw);
        let mut rot = square(10.0);
        rot.rotate_left(2);
        assert_eq!(Region::polygon(&rot, &[]).unwrap(), ccw);
        // chiusura esplicita e duplicati consecutivi
        let mut dup = square(10.0);
        dup.insert(1, [0.0, 0.0]);
        dup.push([0.0, 0.0]);
        assert_eq!(Region::polygon(&dup, &[]).unwrap(), ccw);
        assert!(ccw.rings()[0].is_ccw());
        assert_eq!(ccw.rings()[0].points()[0], [0, 0]);
    }

    #[test]
    fn hole_is_clockwise_and_subtracts_area() {
        let hole = vec![[2.0, 2.0], [4.0, 2.0], [4.0, 4.0], [2.0, 4.0]]; // antiorario in ingresso
        let r = Region::polygon(&square(10.0), &[hole]).unwrap();
        assert_eq!(r.rings().len(), 2);
        assert_eq!(r.area_mm2(), 96.0);
        assert_eq!(r.rings().iter().filter(|x| !x.is_ccw()).count(), 1);
        assert!(r.validate().is_ok());
    }

    #[test]
    fn ring_order_does_not_depend_on_input_order() {
        let h1 = vec![[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]];
        let h2 = vec![[5.0, 5.0], [6.0, 5.0], [6.0, 6.0], [5.0, 6.0]];
        let a = Region::polygon(&square(10.0), &[h1.clone(), h2.clone()]).unwrap();
        let b = Region::polygon(&square(10.0), &[h2, h1]).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn degenerate_inputs_are_rejected() {
        let e = |p: &[[f64; 2]]| Region::polygon(p, &[]).unwrap_err();
        assert_eq!(e(&[[0.0, 0.0], [1.0, 0.0]]), Shape2Error::TooFewVertices);
        assert_eq!(
            e(&[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]),
            Shape2Error::ZeroArea
        );
        assert_eq!(
            e(&[[0.0, 0.0], [f64::NAN, 0.0], [1.0, 1.0]]),
            Shape2Error::NonFinite
        );
        assert_eq!(
            e(&[[0.0, 0.0], [2e6, 0.0], [1.0, 1.0]]),
            Shape2Error::OutOfRange
        );
    }

    #[test]
    fn bowtie_is_self_intersecting_e6104() {
        let bow = [[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]];
        // simmetrico: area netta 0, l'errore arriva gia' dal costruttore
        let err = Region::polygon(&bow, &[]).unwrap_err();
        assert_eq!(err, Shape2Error::SelfIntersecting);
        assert_eq!(err.code(), "E6104");
        // asimmetrico: costruzione ok, errore da validate()
        let bow2 = [[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 4.0]];
        let err = Region::polygon(&bow2, &[]).unwrap().validate().unwrap_err();
        assert_eq!(err.code(), "E6104");
    }

    #[test]
    fn spike_and_touching_rings_are_rejected() {
        // spigolo che torna indietro su se stesso
        let spike = [[0.0, 0.0], [10.0, 0.0], [5.0, 0.0], [5.0, 5.0]];
        assert!(Region::polygon(&spike, &[]).unwrap().validate().is_err());
        // foro che tocca il bordo esterno in un vertice
        let touching = vec![[0.0, 0.0], [2.0, 1.0], [1.0, 2.0]];
        assert!(
            Region::polygon(&square(10.0), &[touching])
                .unwrap()
                .validate()
                .is_err()
        );
        // foro che attraversa il bordo
        let crossing = vec![[8.0, 8.0], [12.0, 8.0], [12.0, 12.0], [8.0, 12.0]];
        assert!(
            Region::polygon(&square(10.0), &[crossing])
                .unwrap()
                .validate()
                .is_err()
        );
    }

    #[test]
    fn concave_polygon_is_valid() {
        let l = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [4.0, 4.0],
            [4.0, 10.0],
            [0.0, 10.0],
        ];
        let r = Region::polygon(&l, &[]).unwrap();
        assert!(r.validate().is_ok());
        assert_eq!(r.area_mm2(), 64.0);
    }

    #[test]
    fn quantization_snaps_to_the_grid() {
        let a = Region::polygon(&[[0.0, 0.0], [1.0000001, 0.0], [1.0, 1.0]], &[]).unwrap();
        let b = Region::polygon(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], &[]).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn empty_region_is_valid() {
        let e = Region::empty();
        assert!(e.is_empty());
        assert_eq!(e.area_mm2(), 0.0);
        assert_eq!(e.bbox_mm(), None);
        assert!(e.validate().is_ok());
    }

    #[test]
    fn inscribed_circle_area_matches_polygon_formula() {
        let n = 64usize;
        let r = 5.0f64;
        let pts: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / n as f64;
                [r * t.cos(), r * t.sin()]
            })
            .collect();
        let region = Region::polygon(&pts, &[]).unwrap();
        let expected = 0.5 * n as f64 * r * r * (std::f64::consts::TAU / n as f64).sin();
        assert!(((region.area_mm2() - expected) / expected).abs() < 1e-6);
        assert!(region.validate().is_ok());
    }
}
