// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

export interface PaneSizes {
  files: number;
  editor: number;
  inspector: number;
  problems: number;
}

export const DEFAULT_PANES: PaneSizes = { files: 220, editor: 460, inspector: 290, problems: 180 };
export const PANE_LIMITS: Record<keyof PaneSizes, [number, number]> = {
  files: [160, 420],
  editor: [260, 1400],
  inspector: [220, 640],
  problems: [80, 500],
};
const KEY = 'sloth-studio.panes';

export function clampPane(pane: keyof PaneSizes, value: number): number {
  const [min, max] = PANE_LIMITS[pane];
  return Number.isFinite(value) ? Math.round(Math.min(max, Math.max(min, value))) : DEFAULT_PANES[pane];
}

export function loadPanes(): PaneSizes {
  const out = { ...DEFAULT_PANES };
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<PaneSizes>;
    for (const k of Object.keys(out) as (keyof PaneSizes)[]) {
      if (typeof saved[k] === 'number') out[k] = clampPane(k, saved[k]);
    }
  } catch {
    // Storage unavailable: keep defaults.
  }
  return out;
}

export function savePanes(sizes: PaneSizes): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(sizes));
  } catch {
    // Non-blocking preference.
  }
}
