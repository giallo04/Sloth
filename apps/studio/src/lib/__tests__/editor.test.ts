// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  applyTextChanges,
  editsForFix,
  isCurrentRev,
  machineFixChanges,
} from '../diagnostics/fixes';
import { detectLineMeta, normalizeForEditor, restoreLineMeta } from '../project/fileMeta';
import type { Diagnostic } from '../protocol/types';

describe('file line ending and BOM preservation', () => {
  it('round-trips UTF-8 BOM, CRLF, and emoji comments losslessly', () => {
    const original = '\uFEFFsloth 1.2; // 🦥 café\r\npart P() { box(size: [10mm, 10mm, 10mm]) }\r\n';
    const meta = detectLineMeta(original);
    expect(meta.hasBom).toBe(true);
    expect(meta.eol).toBe('\r\n');

    const normalized = normalizeForEditor(original);
    expect(normalized.startsWith('\uFEFF')).toBe(false);
    expect(normalized.includes('\r\n')).toBe(false);
    expect(normalized.includes('🦥')).toBe(true);

    expect(restoreLineMeta(normalized, meta)).toBe(original);
  });

  it('keeps LF files without BOM untouched', () => {
    const original = 'sloth 1.2;\npart A() { sphere(r: 5mm) }\n';
    const meta = detectLineMeta(original);
    expect(meta.hasBom).toBe(false);
    expect(meta.eol).toBe('\n');
    expect(restoreLineMeta(normalizeForEditor(original), meta)).toBe(original);
  });
});

describe('diagnostic fixes (B1 & B2 regression tests)', () => {
  const sampleDiag: Diagnostic = {
    code: 'FRM-E4012',
    severity: 'error',
    message: 'bare number without unit',
    span: {
      file: 'a.sloth',
      start: { line: 1, col: 10, offset: 9 },
      end: { line: 1, col: 12, offset: 11 },
    },
    labels: [],
    help: 'add mm',
    fixes: [
      {
        description: 'insert mm',
        applicability: 'machine',
        edits: [{ file: 'a.sloth', start: { offset: 11 }, end: { offset: 11 }, replacement: 'mm' }],
      },
      {
        description: 'insert cm (suggestion)',
        applicability: 'suggestion',
        edits: [{ file: 'a.sloth', start: { offset: 11 }, end: { offset: 11 }, replacement: 'cm' }],
      },
    ],
    data: {},
    stack: [],
  };

  it('B1/B2: applies only the selected fix from diagnostic.fixes', () => {
    const src = 'let x = [10, 20];';
    const chosen = editsForFix(sampleDiag.fixes[1], 'a.sloth', src.length);
    expect(applyTextChanges(src, chosen)).toBe('let x = [10cm, 20];');
  });

  it('Fix all applies only machine-applicability fixes', () => {
    const src = 'let x = [10, 20];';
    const changes = machineFixChanges([sampleDiag], 'a.sloth', src.length);
    expect(applyTextChanges(src, changes)).toBe('let x = [10mm, 20];');
  });

  it('discards out-of-order stale revisions', () => {
    expect(isCurrentRev(4, 5)).toBe(false);
    expect(isCurrentRev(5, 5)).toBe(true);
  });
});

describe('B5 keyword sync with Rust lexer', () => {
  it('Rust token.rs includes param keyword for language_metadata', () => {
    const tokenRsPath = resolve(__dirname, '../../../../../crates/sloth-syntax/src/token.rs');
    const content = readFileSync(tokenRsPath, 'utf8');
    expect(content).toContain('("param", Kw::Param)');
  });
});
