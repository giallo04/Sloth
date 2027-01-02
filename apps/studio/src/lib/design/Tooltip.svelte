<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { tick } from 'svelte';

  let text = $state('');
  let x = $state(0);
  let y = $state(0);
  let el: HTMLDivElement | undefined = $state();
  let target: Element | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;

  function hide(): void {
    clearTimeout(timer);
    target = null;
    text = '';
  }

  function show(e: Event): void {
    const next = (e.target as Element | null)?.closest?.('[data-tip]') ?? null;
    if (next === target) return;
    hide();
    if (!next) return;
    target = next;
    timer = setTimeout(async () => {
      if (!next.isConnected) return;
      text = next.getAttribute('data-tip') ?? '';
      await tick();
      if (!el) return;
      const r = next.getBoundingClientRect();
      const w = el.offsetWidth;
      const h = el.offsetHeight;
      x = Math.max(6, Math.min(r.left + r.width / 2 - w / 2, window.innerWidth - w - 6));
      y = r.bottom + 6 + h > window.innerHeight ? Math.max(6, r.top - h - 6) : r.bottom + 6;
    }, 300);
  }
</script>

<svelte:window onpointerover={show} onfocusin={show} onpointerdown={hide} onkeydown={hide} onblur={hide} />

{#if text}
  <div bind:this={el} class="tip" role="tooltip" style="left: {x}px; top: {y}px">{text}</div>
{/if}

<style>
  .tip { position: fixed; z-index: 60; max-width: 260px; padding: 4px 8px; font-size: var(--text-xs); background: var(--surface-subtle); color: var(--text); border: 1px solid var(--accent-strong); border-radius: 4px; pointer-events: none; }
</style>
