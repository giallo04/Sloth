// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import type { DiagEdit, DiagFix, Diagnostic } from '../protocol/types';

export interface TextChange {
  from: number;
  to: number;
  insert: string;
}

/** Discards stale async responses whose buffer revision is older than current. */
export function isCurrentRev(responseRev: number, currentRev: number): boolean {
  return responseRev === currentRev;
}

/**
 * Converts a single `DiagFix` into non-overlapping edits for CodeMirror (fixes B1 & B2).
 * Only edits belonging to `targetFile` are included.
 */
export function editsForFix(fix: DiagFix, targetFile: string, docLength: number): TextChange[] {
  return fix.edits
    .filter((e: DiagEdit) => e.file === targetFile || targetFile === '')
    .map((e: DiagEdit) => ({
      from: Math.max(0, Math.min(e.start.offset, docLength)),
      to: Math.max(0, Math.min(e.end.offset, docLength)),
      insert: e.replacement,
    }))
    .sort((a, b) => b.from - a.from || b.to - a.to);
}

/**
 * Collects all safe `machine`-applicability fixes across diagnostics (for "Fix all").
 * Deduplicates identical `(from, to, insert)` edits and drops overlaps.
 */
export function machineFixChanges(
  diagnostics: readonly Diagnostic[],
  targetFile: string,
  docLength: number,
): TextChange[] {
  const seen = new Set<string>();
  const all: TextChange[] = [];

  for (const diag of diagnostics) {
    // B1 fix: always read `fixes` array (never legacy singular `fix`).
    for (const fix of diag.fixes ?? []) {
      if (fix.applicability !== 'machine') continue;
      for (const ch of editsForFix(fix, targetFile, docLength)) {
        const key = `${ch.from}:${ch.to}:${ch.insert}`;
        if (!seen.has(key)) {
          seen.add(key);
          all.push(ch);
        }
      }
    }
  }

  // Sort ascending to filter overlaps, then return descending for safe sequential application.
  const asc = all.sort((a, b) => a.from - b.from || a.to - b.to);
  const nonOverlapping: TextChange[] = [];
  let cursor = -1;
  for (const ch of asc) {
    if (ch.from < cursor) continue;
    nonOverlapping.push(ch);
    cursor = ch.to;
  }
  return nonOverlapping.sort((a, b) => b.from - a.from || b.to - a.to);
}

/** Pure string helper to apply `TextChange[]` (used in tests and fallback paths). */
export function applyTextChanges(source: string, changes: readonly TextChange[]): string {
  const sorted = [...changes].sort((a, b) => b.from - a.from || b.to - a.to);
  let out = source;
  for (const ch of sorted) {
    out = out.slice(0, ch.from) + ch.insert + out.slice(ch.to);
  }
  return out;
}
