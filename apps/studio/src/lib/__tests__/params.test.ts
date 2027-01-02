// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import { describe, expect, it } from 'vitest';
import { GALLERY_TEMPLATES } from '../examples/gallery';
import {
  buildSetOverrides,
  parseParams,
  suggestRange,
  writeParamToSource,
} from '../params/params';

describe('parameter extraction and overrides', () => {
  const sample = `sloth 1.2;
// Outer width
param width = 40mm;
// Include lid
param lid = true;
// Label text
param label = "Sloth";
`;

  it('extracts typed params with comment descriptions', () => {
    const params = parseParams(sample);
    expect(params).toHaveLength(3);
    expect(params[0]).toMatchObject({
      name: 'width',
      kind: 'number',
      numericValue: 40,
      unit: 'mm',
      description: 'Outer width',
      min: 10,
      max: 160,
    });
    expect(params[1]).toMatchObject({ name: 'lid', kind: 'bool', boolValue: true });
    expect(params[2]).toMatchObject({ name: 'label', kind: 'string', rawDefault: 'Sloth' });
  });

  it('handles zero and negative defaults in suggestRange', () => {
    expect(suggestRange(0)).toEqual({ min: -20, max: 20, step: 0.5 });
    const neg = suggestRange(-10);
    expect(neg.min).toBeLessThan(neg.max);
    expect(neg.min).toBe(-40);
    expect(neg.max).toBe(-2.5);
  });

  it('builds --set overrides without mutating source and writes back cleanly', () => {
    const params = parseParams(sample);
    const overrides = buildSetOverrides(params, { width: 60, lid: true, label: 'Sloth' });
    expect(overrides).toEqual({ width: '60mm' });

    const rewritten = writeParamToSource(sample, params[0], '60mm');
    expect(rewritten).toContain('param width = 60mm;');
    expect(rewritten).toContain('param lid = true;');
  });
});

describe('gallery templates', () => {
  it('provides unique IDs and non-empty Sloth sources', () => {
    const ids = GALLERY_TEMPLATES.map((t) => t.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const tpl of GALLERY_TEMPLATES) {
      expect(tpl.source).toContain('sloth 1.2;');
      expect(tpl.source).toContain('part ');
    }
  });
});
