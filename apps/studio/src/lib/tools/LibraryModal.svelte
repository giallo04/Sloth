<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import Dialog from '../design/Dialog.svelte';
  import Button from '../design/Button.svelte';
  import { builtinSnippet } from './helpers';
  import type { BuiltinMeta, LanguageMetadata } from '../protocol/types';
  import type { Locale } from '../i18n';

  interface Props {
    open: boolean;
    locale: Locale;
    metadata: LanguageMetadata | null;
    onclose: () => void;
    oninsert: (snippet: string) => void;
  }

  let { open, locale, metadata, onclose, oninsert }: Props = $props();
  let query = $state('');

  let filtered = $derived(
    (metadata?.builtins ?? []).filter((b: BuiltinMeta) => {
      const q = query.trim().toLowerCase();
      if (!q) return true;
      return (
        b.name.toLowerCase().includes(q) ||
        b.module.toLowerCase().includes(q) ||
        b.signature.toLowerCase().includes(q)
      );
    }).slice(0, 60),
  );
</script>

<Dialog
  {open}
  title={locale === 'it' ? 'Libreria builtin' : 'Builtin library'}
  closeLabel={locale === 'it' ? 'Chiudi' : 'Close'}
  {onclose}
>
  <input
    class="search"
    type="text"
    bind:value={query}
    placeholder={locale === 'it' ? 'Cerca builtin o modulo…' : 'Search builtin or module…'}
    aria-label={locale === 'it' ? 'Cerca builtin' : 'Search builtins'}
  />

  {#if !metadata}
    <p class="muted">
      {locale === 'it'
        ? 'Metadati disponibili quando il worker del motore è connesso.'
        : 'Metadata is available when the engine worker is connected.'}
    </p>
  {:else}
    <p class="count tabular">
      {filtered.length} / {metadata.builtins.length}
    </p>
    <ul class="list">
      {#each filtered as b (`${b.module}:${b.name}`)}
        <li class="item">
          <div class="meta">
            <strong>{b.name}</strong>
            <span class="mod">{b.module}</span>
            <code class="sig">{b.signature}</code>
          </div>
          <Button
            variant="ghost"
            size="sm"
            onclick={() => {
              oninsert(builtinSnippet(b));
              onclose();
            }}
          >
            {locale === 'it' ? 'Inserisci' : 'Insert'}
          </Button>
        </li>
      {/each}
    </ul>
  {/if}
</Dialog>

<style>
  .search {
    width: 100%;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg);
    font-size: var(--text-xs);
    margin-bottom: var(--space-2);
  }
  .count {
    margin: 0 0 var(--space-2);
    font-size: 11px;
    color: var(--text-muted);
  }
  .muted {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 300px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 6px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg);
  }
  .meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .meta strong {
    font-size: var(--text-xs);
  }
  .mod {
    font-size: 11px;
    color: var(--text-muted);
  }
  .sig {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--accent-strong);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
