<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { RotateCcw, Code2 } from '@lucide/svelte';
  import Button from '../design/Button.svelte';
  import type { ParamDef } from './params';
  import { t, type Locale } from '../i18n';

  interface Props {
    locale: Locale;
    params: readonly ParamDef[];
    values: Record<string, string | number | boolean>;
    onchange: (name: string, val: string | number | boolean) => void;
    onreset: () => void;
    onwrite: (param: ParamDef, formatted: string) => void;
  }

  let { locale, params, values, onchange, onreset, onwrite }: Props = $props();

  function currentOf(p: ParamDef): string | number | boolean {
    return (
      values[p.name] ??
      (p.kind === 'bool'
        ? Boolean(p.boolValue)
        : p.kind === 'number'
          ? Number(p.numericValue ?? 0)
          : p.rawDefault)
    );
  }

  function formatForSource(p: ParamDef, val: string | number | boolean): string {
    if (p.kind === 'bool') return String(Boolean(val));
    if (p.kind === 'string') return `"${String(val)}"`;
    return `${val}${p.unit}`;
  }
</script>

{#if params.length === 0}
  <p class="empty">{t(locale, 'params.empty')}</p>
{:else}
  <div class="param-header">
    <span class="count tabular">{params.length} param</span>
    <Button variant="ghost" size="sm" onclick={onreset}>
      <RotateCcw size={12} /> {t(locale, 'params.reset')}
    </Button>
  </div>

  <div class="param-list">
    {#each params as p (p.name)}
      <div class="param-row">
        <div class="param-top">
          <label for={`param-${p.name}`} class="param-name">{p.name}</label>
          <button
            type="button"
            class="write-btn"
            title={t(locale, 'params.write')}
            aria-label={`${t(locale, 'params.write')}: ${p.name}`}
            onclick={() => onwrite(p, formatForSource(p, currentOf(p)))}
          >
            <Code2 size={12} />
          </button>
        </div>
        {#if p.description}
          <p class="param-desc">{p.description}</p>
        {/if}

        {#if p.kind === 'number'}
          <div class="num-controls">
            <input
              type="range"
              min={p.min}
              max={p.max}
              step={p.step}
              value={Number(currentOf(p))}
              oninput={(e) => onchange(p.name, Number((e.currentTarget as HTMLInputElement).value))}
            />
            <div class="num-box">
              <input
                id={`param-${p.name}`}
                type="number"
                step={p.step}
                value={Number(currentOf(p))}
                oninput={(e) => onchange(p.name, Number((e.currentTarget as HTMLInputElement).value))}
              />
              {#if p.unit}<span class="unit">{p.unit}</span>{/if}
            </div>
          </div>
        {:else if p.kind === 'bool'}
          <label class="bool-control">
            <input
              id={`param-${p.name}`}
              type="checkbox"
              checked={Boolean(currentOf(p))}
              onchange={(e) => onchange(p.name, (e.currentTarget as HTMLInputElement).checked)}
            />
            <span>{Boolean(currentOf(p)) ? 'true' : 'false'}</span>
          </label>
        {:else}
          <input
            id={`param-${p.name}`}
            class="text-control"
            type="text"
            value={String(currentOf(p))}
            oninput={(e) => onchange(p.name, (e.currentTarget as HTMLInputElement).value)}
          />
        {/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .empty {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .param-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: var(--space-2);
  }
  .count {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .param-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .param-row {
    padding-bottom: var(--space-2);
    border-bottom: 1px solid var(--border);
  }
  .param-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .param-name {
    font-weight: 600;
    font-size: var(--text-xs);
  }
  .write-btn {
    border: none;
    background: transparent;
    color: var(--text-muted);
    padding: 2px 4px;
    border-radius: 4px;
  }
  .write-btn:hover {
    background: var(--surface-subtle);
    color: var(--accent-strong);
  }
  .param-desc {
    margin: 2px 0 6px;
    font-size: 11px;
    color: var(--text-muted);
  }
  .num-controls {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .num-controls input[type='range'] {
    flex: 1;
    accent-color: var(--accent-strong);
  }
  .num-box {
    display: flex;
    align-items: center;
    gap: 2px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: 2px 6px;
    background: var(--bg);
  }
  .num-box input {
    width: 52px;
    border: none;
    background: transparent;
    font-variant-numeric: tabular-nums;
    font-size: var(--text-xs);
    text-align: right;
    outline: none;
  }
  .unit {
    font-size: 11px;
    color: var(--text-muted);
  }
  .bool-control {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
  }
  .text-control {
    width: 100%;
    padding: 4px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg);
    font-size: var(--text-xs);
  }
</style>
