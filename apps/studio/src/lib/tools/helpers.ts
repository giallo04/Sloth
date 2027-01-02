// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import type { BuiltinMeta, Diagnostic } from '../protocol/types';

/** Generates a paste-ready MCP server JSON config pointing at the bundled binaries. */
export function buildMcpConfig(mcpPath: string, slothPath: string): string {
  return JSON.stringify(
    {
      mcpServers: {
        sloth: {
          command: mcpPath,
          env: {
            SLOTH_BIN: slothPath,
          },
        },
      },
    },
    null,
    2,
  );
}

/** Builds a clean call snippet from engine `BuiltinMeta` without duplicating signatures. */
export function builtinSnippet(b: BuiltinMeta): string {
  const args = b.params
    .filter((p) => p.default === null)
    .map((p) => (p.positional !== null ? p.name : `${p.name}: ${p.name}`))
    .join(', ');
  return `${b.name}(${args})`;
}

/** Filters diagnostics down to printability/DFAM findings (`FRM-P*` and open-mesh codes). */
export function printabilityDiagnostics(diags: readonly Diagnostic[]): Diagnostic[] {
  return diags.filter(
    (d) =>
      d.code.startsWith('FRM-P') ||
      d.code === 'FRM-E9900' ||
      d.code === 'FRM-W9900' ||
      d.code === 'FRM-W9902',
  );
}

/** Builds a privacy-safe diagnostic summary for "Report an issue" (no source included). */
export function buildIssueSummary(
  appVersion: string,
  lastError: string | null,
  diagCount: number,
): string {
  const ua = typeof navigator !== 'undefined' ? navigator.userAgent : 'unknown';
  return [
    `Sloth Studio ${appVersion}`,
    `Platform: ${ua}`,
    `Diagnostics count: ${diagCount}`,
    `Last error: ${lastError ?? 'none'}`,
  ].join('\n');
}
