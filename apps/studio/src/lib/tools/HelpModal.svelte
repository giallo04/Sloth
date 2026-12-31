<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import Dialog from '../design/Dialog.svelte';
  import Button from '../design/Button.svelte';
  import { buildIssueSummary, buildMcpConfig } from './helpers';
  import type { Locale } from '../i18n';

  interface Props {
    open: boolean;
    locale: Locale;
    lastError: string | null;
    diagCount: number;
    onclose: () => void;
    oncalibrate: () => void;
    onmigrate: () => void;
  }

  let { open, locale, lastError, diagCount, onclose, oncalibrate, onmigrate }: Props = $props();
  let copied = $state<string | null>(null);

  const mcpSnippet = buildMcpConfig('sloth-mcp', 'sloth');

  async function copyText(label: string, text: string): Promise<void> {
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
      try {
        await navigator.clipboard.writeText(text);
        copied = label;
        setTimeout(() => {
          if (copied === label) copied = null;
        }, 1500);
      } catch {
        // Ignore clipboard errors in restricted contexts.
      }
    }
  }
</script>

<Dialog
  {open}
  title={locale === 'it' ? 'Guida, strumenti e assistente AI' : 'Guide, tools & AI assistant'}
  closeLabel={locale === 'it' ? 'Chiudi' : 'Close'}
  {onclose}
>
  <div class="section">
    <h3>{locale === 'it' ? 'Azioni rapide' : 'Quick actions'}</h3>
    <div class="row">
      <Button variant="secondary" size="sm" onclick={() => { oncalibrate(); onclose(); }}>
        {locale === 'it' ? 'Stampa di calibrazione' : 'Calibration print'}
      </Button>
      <Button variant="secondary" size="sm" onclick={() => { onmigrate(); onclose(); }}>
        {locale === 'it' ? 'Migra a Sloth 2.0' : 'Migrate to Sloth 2.0'}
      </Button>
    </div>
  </div>

  <div class="section">
    <h3>{locale === 'it' ? 'Collega un assistente AI (MCP)' : 'Connect an AI assistant (MCP)'}</h3>
    <pre class="code">{mcpSnippet}</pre>
    <Button variant="ghost" size="sm" onclick={() => void copyText('mcp', mcpSnippet)}>
      {copied === 'mcp'
        ? (locale === 'it' ? 'Copiato' : 'Copied')
        : (locale === 'it' ? 'Copia configurazione MCP' : 'Copy MCP config')}
    </Button>
  </div>

  <div class="section">
    <h3>{locale === 'it' ? 'Segnala un problema' : 'Report an issue'}</h3>
    <p class="muted">
      {locale === 'it'
        ? 'Copia versione, sistema e ultimo errore senza includere il sorgente.'
        : 'Copies version, platform and last error without including your source.'}
    </p>
    <Button
      variant="ghost"
      size="sm"
      onclick={() => void copyText('issue', buildIssueSummary('0.1.0', lastError, diagCount))}
    >
      {copied === 'issue'
        ? (locale === 'it' ? 'Copiato' : 'Copied')
        : (locale === 'it' ? 'Copia info diagnostiche' : 'Copy diagnostic info')}
    </Button>
  </div>
</Dialog>

<style>
  .section {
    margin-bottom: var(--space-3);
  }
  .section:last-child {
    margin-bottom: 0;
  }
  h3 {
    margin: 0 0 6px;
    font-size: var(--text-xs);
    color: var(--text-muted);
    font-weight: 600;
  }
  .row {
    display: flex;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .code {
    margin: 0 0 6px;
    padding: var(--space-2);
    border-radius: var(--radius-control);
    border: 1px solid var(--border);
    background: var(--bg);
    font-family: var(--font-mono);
    font-size: 11px;
    overflow-x: auto;
  }
  .muted {
    margin: 0 0 6px;
    font-size: 11px;
    color: var(--text-muted);
  }
</style>
