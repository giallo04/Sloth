// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

export interface GalleryTemplate {
  id: string;
  fileName: string;
  titleIt: string;
  titleEn: string;
  descriptionIt: string;
  descriptionEn: string;
  source: string;
}

export const GALLERY_TEMPLATES: readonly GalleryTemplate[] = [
  {
    id: 'box',
    fileName: 'scatola_parametrica.sloth',
    titleIt: 'Scatola parametrica',
    titleEn: 'Parametric box',
    descriptionIt: 'Scatola vuota con pareti regolabili',
    descriptionEn: 'Hollow box with adjustable walls',
    source: `sloth 1.2;

// Larghezza esterna
param width: Length = 50mm;
// Profondità esterna
param depth: Length = 36mm;
// Altezza esterna
param height: Length = 22mm;
// Spessore parete
param wall: Length = 2.4mm;

part Scatola() {
    let outer = box(size: [width, depth, height]);
    let inner = move(
        box(size: [width - wall * 2, depth - wall * 2, height]),
        by: [0mm, 0mm, wall]
    );
    outer - inner
}
`,
  },
  {
    id: 'vase',
    fileName: 'vaso.sloth',
    titleIt: 'Vaso',
    titleEn: 'Vase',
    descriptionIt: 'Vaso cilindrico scavato e pronto alla stampa',
    descriptionEn: 'Hollow cylindrical vase ready to print',
    source: `sloth 1.2;

// Diametro base
param diameter: Length = 48mm;
// Altezza totale
param height: Length = 75mm;
// Spessore parete
param wall: Length = 3mm;

part Vaso() {
    let outer = cylinder(d: diameter, h: height, segments: 48);
    let inner = move(
        cylinder(d: diameter - wall * 2, h: height, segments: 48),
        by: [0mm, 0mm, wall]
    );
    outer - inner
}
`,
  },
  {
    id: 'bracket',
    fileName: 'staffa.sloth',
    titleIt: 'Staffa',
    titleEn: 'Bracket',
    descriptionIt: 'Staffa a L con foro di fissaggio',
    descriptionEn: 'L-bracket with mounting hole',
    source: `sloth 1.2;

// Larghezza staffa
param width: Length = 30mm;
// Spessore
param thickness: Length = 5mm;
// Diametro foro
param hole_d: Length = 5mm;

part Staffa() {
    let base = box(size: [width, 32mm, thickness]);
    let upright = move(box(size: [width, thickness, 28mm]), by: [0mm, -13.5mm, 0mm]);
    let bore = move(cylinder(d: hole_d, h: thickness + 2mm, segments: 24), by: [0mm, 6mm, -1mm]);
    (base + upright) - bore
}
`,
  },
  {
    id: 'empty',
    fileName: 'nuovo_modello.sloth',
    titleIt: 'File vuoto',
    titleEn: 'Blank file',
    descriptionIt: 'Parti da un modello minimo',
    descriptionEn: 'Start from a minimal model',
    source: `sloth 1.2;

part Oggetto() {
    box(size: [20mm, 20mm, 20mm])
}
`,
  },
];
