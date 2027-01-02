// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import { describe, expect, it } from 'vitest';
import {
  buildIssueSummary,
  buildMcpConfig,
  builtinSnippet,
  printabilityDiagnostics,
} from '../tools/helpers';
import type { BuiltinMeta, Diagnostic } from '../protocol/types';

describe('M6 tools helpers', () => {
  it('generates valid MCP config JSON with SLOTH_BIN', () => {
    const parsed = JSON.parse(buildMcpConfig('/bin/sloth-mcp', '/bin/sloth'));
    expect(parsed.mcpServers.sloth.command).toBe('/bin/sloth-mcp');
    expect(parsed.mcpServers.sloth.env.SLOTH_BIN).toBe('/bin/sloth');
  });

  it('builds builtin call snippet from required params only', () => {
    const b: BuiltinMeta = {
      name: 'cylinder',
      module: 'shapes',
      ret: 'Solid',
      signature: 'cylinder(h, d:, segments:)',
      params: [
        { name: 'h', kind: 'Length', positional: 0, default: null },
        { name: 'd', kind: 'Length', positional: null, default: null },
        { name: 'segments', kind: 'Int', positional: null, default: '32' },
      ],
    };
    expect(builtinSnippet(b)).toBe('cylinder(h, d: d)');
  });

  it('filters printability/DFAM diagnostics accurately', () => {
    const mk = (code: string): Diagnostic => ({
      code,
      severity: 'warning',
      message: '',
      span: { file: 'a.sloth', start: { line: 1, col: 1, offset: 0 }, end: { line: 1, col: 1, offset: 0 } },
      labels: [],
      help: '',
      fixes: [],
      data: {},
      stack: [],
    });
    const out = printabilityDiagnostics([mk('FRM-E4012'), mk('FRM-P0002'), mk('FRM-E9900')]);
    expect(out.map((d) => d.code)).toEqual(['FRM-P0002', 'FRM-E9900']);
  });

  it('builds issue summary without source code', () => {
    const text = buildIssueSummary('0.1.0', 'timeout', 2);
    expect(text).toContain('Sloth Studio 0.1.0');
    expect(text).toContain('Last error: timeout');
  });
});
