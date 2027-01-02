<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { lintGutter, setDiagnostics } from '@codemirror/lint';
  import type { Diagnostic as SlothDiagnostic, DiagPos } from '../protocol/types';
  import { onDestroy, onMount } from 'svelte';
  import { EditorView, keymap, lineNumbers, highlightActiveLine, drawSelection } from '@codemirror/view';
  import { EditorState, Compartment } from '@codemirror/state';
  import { defaultKeymap, history, historyKeymap, indentWithTab, toggleComment } from '@codemirror/commands';
  import { bracketMatching, HighlightStyle, syntaxHighlighting } from '@codemirror/language';
  import { search, searchKeymap } from '@codemirror/search';
  import { autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap } from '@codemirror/autocomplete';
  import { tags } from '@lezer/highlight';
  import type { LanguageMetadata } from '../protocol/types';
  import type { TextChange } from '../diagnostics/fixes';
  import { createSlothCompletionSource, createSlothLanguage } from './slothLanguage';

  interface Props {
    value: string;
    metadata: LanguageMetadata | null;
    onchange: (next: string) => void;
    onsave?: () => void;
    onformat?: () => void;
    diagnostics?: readonly SlothDiagnostic[];
    activePath?: string;
  }

  let { value, metadata, onchange, onsave, onformat, diagnostics = [], activePath = '' }: Props = $props();

  let hostEl: HTMLDivElement | undefined = $state();
  let view: EditorView | null = null;
  let ignoreExternal = false;
  const langCompartment = new Compartment();

  const slothTheme = EditorView.theme({
    '&': {
      height: '100%',
      backgroundColor: 'var(--surface)',
      color: 'var(--text)',
      fontFamily: 'var(--font-mono)',
      fontSize: '13px',
    },
    '.cm-content': {
      caretColor: 'var(--accent-strong)',
      padding: '8px 0',
    },
    '.cm-gutters': {
      backgroundColor: 'var(--bg)',
      color: 'var(--text-muted)',
      borderRight: '1px solid var(--border)',
    },
    '.cm-activeLine': {
      backgroundColor: 'color-mix(in srgb, var(--surface-subtle) 55%, transparent)',
    },
    '.cm-activeLineGutter': {
      backgroundColor: 'var(--surface-subtle)',
      color: 'var(--text)',
    },
    '.cm-scroller': {
      overflow: 'auto',
      fontFamily: 'var(--font-mono)',
    },
  });

  const slothHighlight = HighlightStyle.define([
    { tag: tags.keyword, color: 'var(--accent-strong)', fontWeight: '600' },
    { tag: tags.function(tags.variableName), color: 'var(--success)' },
    { tag: tags.string, color: 'var(--warning)' },
    { tag: tags.number, color: 'var(--accent-strong)' },
    { tag: tags.comment, color: 'var(--text-muted)', fontStyle: 'italic' },
    { tag: tags.color, color: 'var(--error)' },
  ]);

  function languageExtensions(meta: LanguageMetadata | null) {
    if (!meta) return [];
    return [
      createSlothLanguage(meta),
      autocompletion({ override: [createSlothCompletionSource(meta)] }),
    ];
  }

  /** Line/column (1-based) to document offset, clamped: diagnostics may lag behind edits. */
  function offsetOf(pos: Pick<DiagPos, 'line' | 'col'>): number {
    const doc = view!.state.doc;
    const line = doc.line(Math.max(1, Math.min(pos.line, doc.lines)));
    return Math.min(line.to, line.from + Math.max(0, pos.col - 1));
  }

  export function goTo(line: number, col: number): void {
    if (!view) return;
    view.dispatch({ selection: { anchor: offsetOf({ line, col }) }, scrollIntoView: true });
    view.focus();
  }

  export function applyChanges(changes: readonly TextChange[]): void {
    if (!view || changes.length === 0) return;
    view.dispatch({
      changes: changes.map((c) => ({ from: c.from, to: c.to, insert: c.insert })),
    });
    view.focus();
  }

  export function insertAtCursor(text: string): void {
    if (!view) return;
    view.dispatch(view.state.replaceSelection(text));
    view.focus();
  }

  onMount(() => {
    if (!hostEl) return;
    const state = EditorState.create({
      doc: value,
      extensions: [
        lineNumbers(),
        lintGutter(),
        drawSelection(),
        highlightActiveLine(),
        history(),
        bracketMatching(),
        closeBrackets(),
        search(),
        syntaxHighlighting(slothHighlight),
        slothTheme,
        langCompartment.of(languageExtensions(metadata)),
        keymap.of([
          {
            key: 'Mod-s',
            run: () => {
              onsave?.();
              return true;
            },
          },
          {
            key: 'Shift-Alt-f',
            run: () => {
              onformat?.();
              return true;
            },
          },
          {
            key: 'Mod-/',
            run: toggleComment,
          },
          ...closeBracketsKeymap,
          ...defaultKeymap,
          ...searchKeymap,
          ...historyKeymap,
          ...completionKeymap,
          indentWithTab,
        ]),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !ignoreExternal) {
            ignoreExternal = true;
            onchange(update.state.doc.toString());
            ignoreExternal = false;
          }
        }),
      ],
    });
    view = new EditorView({ state, parent: hostEl });
  });

  $effect(() => {
    const next = value;
    if (!view || ignoreExternal) return;
    const current = view.state.doc.toString();
    if (next !== current) {
      // External update: must not echo back through onchange.
      ignoreExternal = true;
      view.dispatch({
        changes: { from: 0, to: current.length, insert: next },
      });
      ignoreExternal = false;
    }
  });

  $effect(() => {
    const meta = metadata;
    if (!view) return;
    view.dispatch({
      effects: langCompartment.reconfigure(languageExtensions(meta)),
    });
  });

  $effect(() => {
    const list = diagnostics.filter((d) => !d.span.file || d.span.file === activePath);
    if (!view) return;
    const marks = list
      .map((d) => {
        const from = offsetOf(d.span.start);
        const to = Math.max(from, offsetOf(d.span.end));
        return { from, to, severity: d.severity, message: `${d.code}: ${d.message}` };
      })
      .sort((a, b) => a.from - b.from);
    view.dispatch(setDiagnostics(view.state, marks));
  });

  onDestroy(() => {
    view?.destroy();
    view = null;
  });
</script>

<div class="editor-host" bind:this={hostEl}></div>

<style>
  .editor-host {
    width: 100%;
    height: 100%;
    min-height: 0;
  }
</style>
