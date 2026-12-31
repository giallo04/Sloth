<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import Dialog from '../design/Dialog.svelte';
  import { GALLERY_TEMPLATES, type GalleryTemplate } from './gallery';
  import type { Locale } from '../i18n';

  interface Props {
    open: boolean;
    locale: Locale;
    onclose: () => void;
    onselect: (tpl: GalleryTemplate) => void;
  }

  let { open, locale, onclose, onselect }: Props = $props();
</script>

<Dialog
  {open}
  title={locale === 'it' ? 'Esempi' : 'Examples'}
  closeLabel={locale === 'it' ? 'Chiudi' : 'Close'}
  {onclose}
>
  <div class="gallery-grid">
    {#each GALLERY_TEMPLATES as tpl (tpl.id)}
      <button type="button" class="card" onclick={() => { onselect(tpl); onclose(); }}>
        <strong>{locale === 'it' ? tpl.titleIt : tpl.titleEn}</strong>
        <span>{locale === 'it' ? tpl.descriptionIt : tpl.descriptionEn}</span>
      </button>
    {/each}
  </div>
</Dialog>

<style>
  .gallery-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: var(--space-2);
  }
  .card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    padding: var(--space-3);
    text-align: left;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg);
    color: var(--text);
    transition: border-color var(--motion-fast), background var(--motion-fast);
  }
  .card:hover {
    border-color: var(--accent-strong);
    background: var(--surface-subtle);
  }
  .card strong {
    font-size: var(--text-sm);
  }
  .card span {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
</style>
