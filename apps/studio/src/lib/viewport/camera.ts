// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

export type CameraView = 'iso' | 'front' | 'back' | 'left' | 'right' | 'top' | 'bottom';
export type SectionAxis = 'none' | 'x' | 'y' | 'z';

export interface BedVolume {
  x: number;
  y: number;
  z: number;
}

export const DEFAULT_BED: BedVolume = { x: 256, y: 256, z: 256 };

/** Returns true if a model bounding size exceeds the selected printer bed volume. */
export function isOutOfBounds(sizeMm: readonly [number, number, number], bed: BedVolume): boolean {
  return sizeMm[0] > bed.x || sizeMm[1] > bed.y || sizeMm[2] > bed.z;
}

/** Unit direction vector for each canonical CAD camera preset (Z-up). */
export function viewDirection(view: CameraView): [number, number, number] {
  switch (view) {
    case 'front':
      return [0, -1, 0];
    case 'back':
      return [0, 1, 0];
    case 'left':
      return [-1, 0, 0];
    case 'right':
      return [1, 0, 0];
    case 'top':
      return [0, -0.001, 1];
    case 'bottom':
      return [0, 0.001, -1];
    case 'iso':
    default:
      return [0.72, -0.82, 0.62];
  }
}

/** Layer-by-layer reveal plane height along +Z for progress t in [0, 1]. */
export function layerRevealZ(minZ: number, maxZ: number, t: number): number {
  const clamped = Math.max(0, Math.min(1, t));
  const eased = 1 - (1 - clamped) ** 3;
  return minZ + (maxZ - minZ) * eased;
}

/** Live auto-build pauses itself when the previous build exceeded 5000 ms (spec §7.5). */
export const AUTO_BUILD_PAUSE_MS = 5000;
export const AUTO_BUILD_DEBOUNCE_MS = 400;

export function shouldPauseAutoBuild(lastBuildMs: number | null): boolean {
  return lastBuildMs !== null && lastBuildMs > AUTO_BUILD_PAUSE_MS;
}
