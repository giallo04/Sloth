// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import { describe, expect, it } from 'vitest';
import { COMMANDS } from '../commands';
import { catalogEntries } from '../i18n';

function luminance(hex: string): number {
  const clean = hex.replace('#', '');
  const r = parseInt(clean.slice(0, 2), 16) / 255;
  const g = parseInt(clean.slice(2, 4), 16) / 255;
  const b = parseInt(clean.slice(4, 6), 16) / 255;
  const lin = (c: number) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

function contrastRatio(fg: string, bg: string): number {
  const l1 = luminance(fg);
  const l2 = luminance(bg);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

describe('design tokens WCAG AA contrast', () => {
  const pairs: Array<[string, string, string]> = [
    ['light text on bg', '#05070a', '#f4f6f8'],
    ['light text on surface', '#05070a', '#ffffff'],
    ['light text-muted on surface', '#4a5361', '#ffffff'],
    ['light accent-strong on surface', '#00688a', '#ffffff'],
    ['light error on surface', '#b42335', '#ffffff'],
    ['light warning on surface', '#7a5200', '#ffffff'],
    ['light success on surface', '#17693f', '#ffffff'],
    ['light accent-text on accent', '#ffffff', '#05070a'],
    ['dark text on bg', '#eef2f7', '#000000'],
    ['dark text on surface', '#eef2f7', '#08090b'],
    ['dark text-muted on surface', '#97a1b0', '#08090b'],
    ['dark accent-strong on surface', '#4cc9f0', '#08090b'],
    ['dark error on surface', '#ff7a85', '#08090b'],
    ['dark warning on surface', '#f2c14e', '#08090b'],
    ['dark success on surface', '#4ade9b', '#08090b'],
    ['dark accent-text on accent', '#00141c', '#4cc9f0'],
  ];

  for (const [label, fg, bg] of pairs) {
    it(`${label} (${fg} on ${bg}) has contrast >= 4.5:1`, () => {
      expect(contrastRatio(fg, bg)).toBeGreaterThanOrEqual(4.5);
    });
  }
});

describe('i18n catalogs', () => {
  it('Italian and English catalogs have identical non-empty keys', () => {
    const itCat = catalogEntries('it');
    const enCat = catalogEntries('en');
    const itKeys = Object.keys(itCat).sort();
    const enKeys = Object.keys(enCat).sort();
    expect(enKeys).toEqual(itKeys);
    for (const k of itKeys) {
      expect(itCat[k as keyof typeof itCat].trim().length).toBeGreaterThan(0);
      expect(enCat[k as keyof typeof enCat].trim().length).toBeGreaterThan(0);
    }
  });
});

describe('command registry', () => {
  it('has unique IDs and valid i18n keys', () => {
    const itCat = catalogEntries('it');
    const ids = COMMANDS.map((c) => c.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const cmd of COMMANDS) {
      expect(itCat[cmd.labelKey]).toBeTruthy();
      expect(itCat[cmd.groupKey]).toBeTruthy();
    }
  });
});
