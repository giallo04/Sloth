// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Conteggio dei colori di una mesh (M-43): regola DFAM `max_colors` (P0011).

use sloth_kernel::Mesh;

/// Esito del conteggio.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColorsOutcome {
    /// Numero di colori distinti (regione 0 = nessun colore, esclusa).
    pub count: u32,
    /// Valori `0xRRGGBBAA` distinti, in ordine crescente.
    pub colors: Vec<u32>,
}

pub fn color_count(mesh: &Mesh) -> ColorsOutcome {
    let mut colors: Vec<u32> = mesh.regions.iter().copied().filter(|&r| r != 0).collect();
    colors.sort_unstable();
    colors.dedup();
    ColorsOutcome {
        count: colors.len() as u32,
        colors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sloth_kernel::Vec3;

    #[test]
    fn counts_distinct_nonzero_regions() {
        let mut m = Mesh::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            vec![[0, 1, 2], [0, 1, 2], [0, 1, 2]],
        );
        m.regions = vec![5, 5, 0];
        assert_eq!(color_count(&m).count, 1);
        m.regions = vec![5, 7, 0];
        assert_eq!(color_count(&m).colors, vec![5, 7]);
        m.regions = vec![];
        assert_eq!(color_count(&m).count, 0);
    }
}
