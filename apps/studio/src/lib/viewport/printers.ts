// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

/** Build volumes in mm. Keep aligned with `build_volume` in `sloth-core/src/dfam.rs`. */
export const PRINTERS: Record<string, { x: number; y: number; z: number }> = {
  'bambu-a1-mini': { x: 180, y: 180, z: 180 },
  'bambu-a1': { x: 256, y: 256, z: 256 },
  'bambu-p1p': { x: 256, y: 256, z: 256 },
  'bambu-p1s': { x: 256, y: 256, z: 256 },
  'bambu-p2s': { x: 256, y: 256, z: 256 },
  'bambu-x1c': { x: 256, y: 256, z: 256 },
  'bambu-x1e': { x: 256, y: 256, z: 256 },
  'bambu-h2d': { x: 300, y: 320, z: 325 },
  'bambu-h2c': { x: 300, y: 320, z: 325 },
  'generic-256': { x: 256, y: 256, z: 256 },
  'generic-220': { x: 220, y: 220, z: 250 },
};

/** Printer declared by the model (`printer: "…"`), which overrides the Studio choice. */
export function declaredPrinter(source: string): string | null {
  const name = /^\s*printer\s*:\s*"([^"]+)"/m.exec(source)?.[1];
  return name && name in PRINTERS ? name : null;
}
