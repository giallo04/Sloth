<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { Search } from '@lucide/svelte';
  import { COMMANDS } from '../commands';
  import { t, type Locale } from '../i18n';

  interface Props {
    open: boolean;
    locale: Locale;
    onclose: () => void;
    onrun: (commandId: string) => void;
  }

  let { open, locale, onclose, onrun }: Props = $props();
  let query = $state('');
  let activeIndex = $state(0);

  let filtered = $derived(
    COMMANDS.filter((cmd) => {
      const q = query.trim().toLowerCase();
      if (!q) return true;
      const label = t(locale, cmd.labelKey).toLowerCase();
      const group = t(locale, cmd.groupKey).toLowerCase();
      return label.includes(q) || group.includes(q) || cmd.id.toLowerCase().includes(q);
    }),
  );

  function choose(id: string): void {
    onrun(id);
    query = '';
    activeIndex = 0;
    onclose();
  }

  function handleKeydown(e: KeyboardEvent): void {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      onclose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      activeIndex = filtered.length === 0 ? 0 : (activeIndex + 1) % filtered.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      activeIndex = filtered.length === 0 ? 0 : (activeIndex - 1 + filtered.length) % filtered.length;
    } else if (e.key === 'Enter' && filtered[activeIndex]) {
      e.preventDefault();
      choose(filtered[activeIndex].id);
    }
  }
</script>

{#if open}
  <div class="backdrop" role="presentation" onclick={onclose}>
    <div
      class="palette"
      role="dialog"
      aria-modal="true"
      aria-label={t(locale, 'cmd.openPalette')}
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={handleKeydown}
    >
      <div class="search-row">
        <Search size={15} />
        <input
          type="text"
          bind:value={query}
          placeholder={t(locale, 'app.searchPlaceholder')}
          aria-label={t(locale, 'app.searchPlaceholder')}
        />
      </div>
      <ul class="list" role="listbox">
        {#if filtered.length === 0}
          <li class="empty">{t(locale, 'app.noCommands')}</li>
        {:else}
          {#each filtered as cmd, i}
            <li role="option" aria-selected={i === activeIndex}>
              <button
                type="button"
                class={{ item: true, active: i === activeIndex }}
                onmouseenter={() => (activeIndex = i)}
                onclick={() => choose(cmd.id)}
              >
                <span class="label">
                  <span class="group">{t(locale, cmd.groupKey)}</span>
                  {t(locale, cmd.labelKey)}
                </span>
                {#if cmd.shortcut}
                  <kbd>{cmd.shortcut}</kbd>
                {/if}
              </button>
            </li>
          {/each}
        {/if}
      </ul>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: rgba(15, 12, 10, 0.35);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 12vh;
  }
  .palette {
    width: min(520px, calc(100% - 32px));
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-dialog);
    box-shadow: var(--shadow-dialog);
    overflow: hidden;
  }
  .search-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
    color: var(--text-muted);
  }
  .search-row input {
    flex: 1;
    border: none;
    background: transparent;
    color: var(--text);
    outline: none;
    font-size: var(--text-sm);
  }
  .list {
    list-style: none;
    margin: 0;
    padding: var(--space-1);
    max-height: 320px;
    overflow-y: auto;
  }
  .item {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-2) var(--space-3);
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text);
    text-align: left;
  }
  .item.active {
    background: var(--surface-subtle);
  }
  .group {
    color: var(--text-muted);
    font-size: var(--text-xs);
    margin-right: var(--space-2);
  }
  kbd {
    font-family: var(--font-mono);
    font-size: 11px;
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid var(--border);
    color: var(--text-muted);
  }
  .empty {
    padding: var(--space-4);
    text-align: center;
    color: var(--text-muted);
  }
</style>
