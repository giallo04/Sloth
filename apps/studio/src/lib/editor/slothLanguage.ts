// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import { StreamLanguage } from '@codemirror/language';
import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import type { LanguageMetadata } from '../protocol/types';

/** Creates a CodeMirror StreamLanguage derived strictly from engine `LanguageMetadata`. */
export function createSlothLanguage(meta: LanguageMetadata): StreamLanguage<unknown> {
  const keywords = new Set(meta.keywords);
  const builtins = new Set(meta.builtins.map((b) => b.name));
  const units = meta.units.map((u) => u.name).sort((a, b) => b.length - a.length);
  const unitRegex = units.length > 0 ? new RegExp(`^(?:${units.join('|')})\\b`) : null;

  return StreamLanguage.define({
    startState: () => ({ blockComment: false }),
    token(stream, state: { blockComment: boolean }) {
      if (state.blockComment) {
        if (stream.match('*/')) {
          state.blockComment = false;
        } else {
          stream.next();
        }
        return 'comment';
      }
      if (stream.eatSpace()) return null;
      if (stream.match('//')) {
        stream.skipToEnd();
        return 'comment';
      }
      if (stream.match('/*')) {
        state.blockComment = true;
        return 'comment';
      }
      if (stream.match('"')) {
        while (!stream.eol()) {
          const ch = stream.next();
          if (ch === '\\') {
            stream.next();
          } else if (ch === '"') {
            break;
          }
        }
        return 'string';
      }
      if (stream.match(/^#[0-9a-fA-F]{3,8}\b/)) {
        return 'color';
      }
      if (stream.match(/^\d+(?:\.\d+)?/)) {
        if (unitRegex) stream.match(unitRegex);
        return 'number';
      }
      if (stream.match(/^[A-Za-z_][A-Za-z0-9_]*/)) {
        const word = stream.current();
        if (keywords.has(word)) return 'keyword';
        if (builtins.has(word)) return 'function';
        return 'variableName';
      }
      stream.next();
      return null;
    },
    languageData: {
      commentTokens: { line: '//', block: { open: '/*', close: '*/' } },
      closeBrackets: { brackets: ['(', '[', '{', '"'] },
    },
  });
}

/** Creates an autocomplete source derived from engine `LanguageMetadata` (zero hardcoding). */
export function createSlothCompletionSource(meta: LanguageMetadata) {
  const options: Completion[] = [
    ...meta.keywords.map((kw) => ({ label: kw, type: 'keyword' })),
    ...meta.builtins.map((b) => ({
      label: b.name,
      type: 'function',
      detail: b.module,
      info: b.signature,
    })),
    ...meta.units.map((u) => ({
      label: u.name,
      type: 'unit',
      detail: u.dim,
    })),
  ];

  return (context: CompletionContext): CompletionResult | null => {
    const word = context.matchBefore(/[A-Za-z_][A-Za-z0-9_]*/);
    if (!word || (word.from === word.to && !context.explicit)) return null;
    return {
      from: word.from,
      options,
      validFor: /^[A-Za-z0-9_]*$/,
    };
  };
}
