// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

export type LineEnding = '\n' | '\r\n';

export interface FileLineMeta {
  hasBom: boolean;
  eol: LineEnding;
}

/** Detects UTF-8 BOM and dominant line ending without altering content. */
export function detectLineMeta(raw: string): FileLineMeta {
  const hasBom = raw.startsWith('\uFEFF');
  const body = hasBom ? raw.slice(1) : raw;
  const crlf = (body.match(/\r\n/g) ?? []).length;
  const lfOnly = (body.replace(/\r\n/g, '').match(/\n/g) ?? []).length;
  return {
    hasBom,
    eol: crlf > lfOnly ? '\r\n' : '\n',
  };
}

/** Normalizes editor text to LF with no BOM (matching compiler stage S1). */
export function normalizeForEditor(raw: string): string {
  const noBom = raw.startsWith('\uFEFF') ? raw.slice(1) : raw;
  return noBom.replace(/\r\n/g, '\n');
}

/** Restores the original BOM and CRLF/LF convention when saving back to disk. */
export function restoreLineMeta(normalized: string, meta: FileLineMeta): string {
  const body = meta.eol === '\r\n' ? normalized.replace(/\r?\n/g, '\r\n') : normalized;
  return meta.hasBom ? `\uFEFF${body}` : body;
}

export interface RecoveryDraft {
  path: string;
  content: string;
  savedAt: number;
}

const DRAFT_PREFIX = 'sloth-studio:draft:';

export function saveDraft(path: string, content: string): void {
  if (typeof localStorage === 'undefined') return;
  try {
    const draft: RecoveryDraft = { path, content, savedAt: Date.now() };
    localStorage.setItem(`${DRAFT_PREFIX}${path}`, JSON.stringify(draft));
  } catch {
    // Quota exceeded or unavailable; ignore gracefully.
  }
}

export function loadDraft(path: string): RecoveryDraft | null {
  if (typeof localStorage === 'undefined') return null;
  try {
    const raw = localStorage.getItem(`${DRAFT_PREFIX}${path}`);
    if (!raw) return null;
    return JSON.parse(raw) as RecoveryDraft;
  } catch {
    return null;
  }
}

export function clearDraft(path: string): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.removeItem(`${DRAFT_PREFIX}${path}`);
  } catch {
    // Ignore.
  }
}
