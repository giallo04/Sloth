<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { X } from '@lucide/svelte';
  import type { Snippet } from 'svelte';

  interface Props {
    open: boolean;
    title: string;
    closeLabel: string;
    onclose: () => void;
    children?: Snippet;
    footer?: Snippet;
  }

  let { open, title, closeLabel, onclose, children, footer }: Props = $props();

  function handleKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && open) {
      e.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
  <div class="backdrop" role="presentation" onclick={onclose}>
    <div
      class="dialog"
      role="dialog"
      aria-modal="true"
      aria-label={title}
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <header class="dialog-head">
        <h2>{title}</h2>
        <button type="button" class="close-btn" aria-label={closeLabel} data-tip={closeLabel} onclick={onclose}>
          <X size={16} />
        </button>
      </header>
      <div class="dialog-body">
        {@render children?.()}
      </div>
      {#if footer}
        <footer class="dialog-foot">
          {@render footer()}
        </footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: rgba(0, 0, 0, 0.7);
    display: grid;
    place-items: center;
    padding: var(--space-4);
  }
  .dialog {
    width: min(460px, 100%);
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-dialog);
    box-shadow: var(--shadow-dialog);
    overflow: hidden;
  }
  .dialog-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
  }
  .dialog-head h2 {
    margin: 0;
    font-size: var(--text-md);
    font-weight: 600;
  }
  .close-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-control);
    border: none;
    background: transparent;
    color: var(--text-muted);
  }
  .close-btn:hover {
    background: var(--surface-subtle);
    color: var(--text);
  }
  .dialog-body {
    padding: var(--space-4);
  }
  .dialog-foot {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border-top: 1px solid var(--border);
    background: var(--bg);
  }
</style>
