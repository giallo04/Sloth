// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `plate`: disposizione automatica a scaffali (§13.5).

#[derive(Debug, Clone, PartialEq)]
pub struct PlateItem {
    pub name: String,
    pub copy: u32,
    /// Ingombro XY (AABB) dell'oggetto già orientato, mm.
    pub w: f64,
    pub d: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub name: String,
    pub copy: u32,
    /// Centro dell'AABB dell'oggetto, nel sistema del layout centrato sull'origine.
    pub x: f64,
    pub y: f64,
    /// L'oggetto esce dal letto.
    pub overflow: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlateLayout {
    /// Nell'ordine di posa: `(−w·d, nome, copia)`.
    pub placements: Vec<Placement>,
    /// Almeno un oggetto esce dal letto → FRM-P0001 con `data.plate`.
    pub overflow: bool,
    /// Ingombro del layout `[W, D]`.
    pub size: [f64; 2],
}

/// Shelf packing su un letto `bed = [W, D]` con distanza `gap` tra oggetti (margine `gap/2`).
/// Nessuna rotazione di 90° in v1.
pub fn pack(items: &[PlateItem], bed: [f64; 2], gap: f64) -> PlateLayout {
    let mut order: Vec<&PlateItem> = items.iter().collect();
    order.sort_by(|a, b| {
        (b.w * b.d)
            .total_cmp(&(a.w * a.d))
            .then_with(|| a.name.cmp(&b.name))
            .then(a.copy.cmp(&b.copy))
    });

    let margin = gap / 2.0;
    let eps = 1e-9;
    let (mut x, mut y, mut row_d, mut row_n) = (margin, margin, 0.0f64, 0usize);
    let mut raw: Vec<(&PlateItem, f64, f64, bool)> = Vec::with_capacity(order.len());
    for it in order {
        if row_n > 0 && x + it.w > bed[0] - margin + eps {
            y += row_d + gap;
            x = margin;
            row_d = 0.0;
            row_n = 0;
        }
        let overflow = x + it.w > bed[0] - margin + eps || y + it.d > bed[1] - margin + eps;
        raw.push((it, x, y, overflow));
        x += it.w + gap;
        row_d = row_d.max(it.d);
        row_n += 1;
    }

    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &(it, px, py, _) in &raw {
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px + it.w);
        max_y = max_y.max(py + it.d);
    }
    if raw.is_empty() {
        return PlateLayout {
            placements: Vec::new(),
            overflow: false,
            size: [0.0, 0.0],
        };
    }
    let (cx, cy) = ((min_x + max_x) / 2.0, (min_y + max_y) / 2.0);
    let placements: Vec<Placement> = raw
        .iter()
        .map(|&(it, px, py, overflow)| Placement {
            name: it.name.clone(),
            copy: it.copy,
            x: px + it.w / 2.0 - cx,
            y: py + it.d / 2.0 - cy,
            overflow,
        })
        .collect();
    PlateLayout {
        overflow: placements.iter().any(|p| p.overflow),
        placements,
        size: [max_x - min_x, max_y - min_y],
    }
}
