<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { FilePlus, FileText, FolderOpen, Save } from '@lucide/svelte';
  import Button from '../design/Button.svelte';
  import { t, type Locale } from '../i18n';

  interface Props {
    locale: Locale;
    folder: string | null;
    files: { name: string; path: string }[];
    recent: string[];
    activePath: string;
    onnew: () => void;
    onopen: () => void;
    onfolder: () => void;
    onsave: () => void;
    onpick: (path: string) => void;
  }

  let { locale, folder, files, recent, activePath, onnew, onopen, onfolder, onsave, onpick }: Props = $props();
</script>

<div class="actions">
  <Button variant="ghost" size="sm" ariaLabel={t(locale, 'file.new')} onclick={onnew}><FilePlus size={15} /></Button>
  <Button variant="ghost" size="sm" ariaLabel={t(locale, 'file.open')} onclick={onopen}><FileText size={15} /></Button>
  <Button variant="ghost" size="sm" ariaLabel={t(locale, 'file.openFolder')} onclick={onfolder}><FolderOpen size={15} /></Button>
  <Button variant="ghost" size="sm" ariaLabel={t(locale, 'file.save')} onclick={onsave}><Save size={15} /></Button>
</div>

{#if !folder}
  <p class="hint">{t(locale, 'file.noFolder')}</p>
  <Button variant="secondary" size="sm" onclick={onfolder}>{t(locale, 'file.openFolder')}</Button>
{:else}
  <p class="hint" data-tip={folder}>{folder.split(/[\\/]/).filter(Boolean).pop()}</p>
  {#each files as f (f.path)}
    <button type="button" class={['row', { active: f.path === activePath }]} data-tip={f.path} onclick={() => onpick(f.path)}>{f.name}</button>
  {:else}
    <p class="hint">{t(locale, 'file.emptyFolder')}</p>
  {/each}
{/if}

{#if recent.length > 0}
  <p class="hint recent">{t(locale, 'file.recent')}</p>
  {#each recent as path (path)}
    <button type="button" class={['row', { active: path === activePath }]} data-tip={path} onclick={() => onpick(path)}>{path.split(/[\\/]/).pop()}</button>
  {/each}
{/if}

<style>
  .recent { margin-top: var(--space-3); }
  .actions { display: flex; gap: var(--space-1); margin-bottom: var(--space-2); }
  .hint { margin: 0 0 var(--space-2); font-size: var(--text-xs); color: var(--text-muted); }
  .row { display: block; width: 100%; padding: 4px 6px; border: none; border-radius: 4px; background: transparent; text-align: left; font-size: var(--text-xs); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row:hover, .row.active { background: var(--surface-subtle); }
  .row.active { color: var(--accent-strong); }
</style>
