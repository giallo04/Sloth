// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import { describe, expect, it } from 'vitest';
import {
  DEFAULT_BED,
  isOutOfBounds,
  layerRevealZ,
  shouldPauseAutoBuild,
  viewDirection,
} from '../viewport/camera';

describe('viewport helpers', () => {
  it('detects when a part exceeds the printer bed volume', () => {
    expect(isOutOfBounds([100, 100, 50], DEFAULT_BED)).toBe(false);
    expect(isOutOfBounds([300, 100, 50], DEFAULT_BED)).toBe(true);
    expect(isOutOfBounds([100, 100, 260], DEFAULT_BED)).toBe(true);
  });

  it('computes monotonic layer reveal plane height along +Z', () => {
    expect(layerRevealZ(0, 100, 0)).toBe(0);
    expect(layerRevealZ(0, 100, 1)).toBe(100);
    expect(layerRevealZ(0, 100, 0.5)).toBeGreaterThan(50);
  });

  it('pauses live auto-build when last build exceeded 5 s', () => {
    expect(shouldPauseAutoBuild(null)).toBe(false);
    expect(shouldPauseAutoBuild(1200)).toBe(false);
    expect(shouldPauseAutoBuild(5001)).toBe(true);
  });

  it('returns valid unit-like camera directions for all presets', () => {
    for (const v of ['iso', 'front', 'back', 'left', 'right', 'top', 'bottom'] as const) {
      const [x, y, z] = viewDirection(v);
      expect(Math.hypot(x, y, z)).toBeGreaterThan(0);
    }
  });
});
