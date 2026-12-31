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
    ['light text on bg', '#211C18', '#F3F4F2'],
    ['light text on surface', '#211C18', '#FFFFFF'],
    ['light bark on surface', '#8A5214', '#FFFFFF'],
    ['light error on surface', '#B3341F', '#FFFFFF'],
    ['light warning on surface', '#855400', '#FFFFFF'],
    ['light success on surface', '#2A6E45', '#FFFFFF'],
    ['honey text on honey', '#241404', '#F2AA5E'],
    ['dark text on bg', '#EEE8E1', '#1D1A17'],
    ['dark text on surface', '#EEE8E1', '#27221E'],
    ['dark bark on surface', '#F2B574', '#27221E'],
    ['dark error on surface', '#F28472', '#27221E'],
    ['dark warning on surface', '#E6B450', '#27221E'],
    ['dark success on surface', '#78C795', '#27221E'],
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
