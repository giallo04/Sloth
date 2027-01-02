<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    variant?: 'primary' | 'secondary' | 'ghost';
    size?: 'sm' | 'md';
    disabled?: boolean;
    type?: 'button' | 'submit' | 'reset';
    title?: string;
    ariaLabel?: string;
    pressed?: boolean;
    onclick?: () => void;
    children?: Snippet;
  }

  let {
    variant = 'secondary',
    size = 'md',
    disabled = false,
    type = 'button',
    title,
    ariaLabel,
    pressed,
    onclick,
    children,
  }: Props = $props();
</script>

<button
  {type}
  class={['sl-btn', `sl-btn-${variant}`, `sl-btn-${size}`]}
  {disabled}
  data-tip={title ?? ariaLabel}
  aria-label={ariaLabel}
  aria-pressed={pressed}
  {onclick}
>
  {@render children?.()}
</button>

<style>
  .sl-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border-radius: var(--radius-control);
    border: 1px solid transparent;
    font-weight: 500;
    white-space: nowrap;
    transition: background var(--motion-fast), border-color var(--motion-fast), opacity var(--motion-fast);
  }
  .sl-btn-sm {
    padding: 4px 8px;
    font-size: var(--text-xs);
  }
  .sl-btn-md {
    padding: 6px 12px;
    font-size: var(--text-sm);
  }
  .sl-btn-primary {
    background: var(--accent);
    color: var(--accent-text);
    border-color: var(--accent);
    font-weight: 600;
  }
  .sl-btn-primary:hover:not(:disabled) {
    background: var(--accent-hover);
    border-color: var(--accent-hover);
  }
  .sl-btn-secondary {
    background: var(--surface);
    color: var(--text);
    border-color: var(--border);
  }
  .sl-btn-secondary:hover:not(:disabled) {
    background: var(--surface-subtle);
  }
  .sl-btn-ghost {
    background: transparent;
    color: var(--text);
    border-color: transparent;
  }
  .sl-btn-ghost:hover:not(:disabled) {
    background: var(--surface-subtle);
  }
  .sl-btn[aria-pressed='true'] {
    background: var(--surface-subtle);
    color: var(--accent-strong);
    border-color: var(--accent-strong);
  }
  .sl-btn:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
