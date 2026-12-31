// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import { describe, expect, it } from 'vitest';
import { GALLERY_TEMPLATES } from '../examples/gallery';
import { clampPane, DEFAULT_PANES, PANE_LIMITS } from '../layout/panes';

describe('resizable panes', () => {
  it('clamps sizes and rejects non-finite values', () => {
    expect(clampPane('editor', 10)).toBe(PANE_LIMITS.editor[0]);
    expect(clampPane('editor', 99999)).toBe(PANE_LIMITS.editor[1]);
    expect(clampPane('files', Number.NaN)).toBe(DEFAULT_PANES.files);
  });
});

describe('gallery templates', () => {
  it('declare every parameter with a type', () => {
    for (const tpl of GALLERY_TEMPLATES) {
      for (const line of tpl.source.split('\n').filter((l) => l.startsWith('param '))) {
        expect(line).toMatch(/^param \w+: \w+ = /);
      }
    }
  });
});
