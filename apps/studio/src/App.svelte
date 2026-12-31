<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import * as THREE from 'three';
  import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
  import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
  import {
    Menu,
    Search,
    Download,
    Folder,
    LayoutGrid,
    BookOpen,
    HelpCircle,
    ChevronDown,
    ChevronUp,
    Sun,
    Moon,
    Languages,
    Play,
    RefreshCw,
    Flame,
    Wrench,
  } from '@lucide/svelte';
  import Button from './lib/design/Button.svelte';
  import Dialog from './lib/design/Dialog.svelte';
  import CommandPalette from './lib/design/CommandPalette.svelte';
  import CodeEditor from './lib/editor/CodeEditor.svelte';
  import { editsForFix, isCurrentRev, machineFixChanges } from './lib/diagnostics/fixes';
  import {
    clearDraft,
    detectLineMeta,
    normalizeForEditor,
    restoreLineMeta,
    saveDraft,
    type FileLineMeta,
  } from './lib/project/fileMeta';
  import { detectLocale, t, type Locale } from './lib/i18n';
  import type {
    BuildResponse,
    CheckResponse,
    DiagFix,
    Diagnostic,
    LanguageMetadata,
    TextTransformResponse,
  } from './lib/protocol/types';

  type Mode = 'simple' | 'code' | 'view';
  type RightTab = 'parameters' | 'inspect' | 'printability';
  type Theme = 'system' | 'light' | 'dark';

  const DEFAULT_SOURCE = `sloth 1.2;\n\nparam width = 40mm;\nparam depth = 28mm;\nparam height = 16mm;\n\npart Box() {\n    box(size: [width, depth, height])\n}\n`;

  let locale = $state<Locale>(detectLocale());
  let theme = $state<Theme>('system');
  let reducedMotion = $state(false);
  let mode = $state<Mode>('code');
  let rightTab = $state<RightTab>('parameters');
  let activeRail = $state<'files' | 'examples' | 'library' | 'help'>('files');
  let problemsOpen = $state(false);
  let paletteOpen = $state(false);
  let exportOpen = $state(false);
  let exportFormat = $state<'3mf' | 'stl' | 'obj' | 'ply' | 'glb' | 'png'>('3mf');

  let activePath = $state('untitled.sloth');
  let source = $state(DEFAULT_SOURCE);
  let savedSource = $state(DEFAULT_SOURCE);
  let lineMeta = $state<FileLineMeta>({ hasBom: false, eol: '\n' });
  let isDirty = $derived(source !== savedSource);
  let bufferRev = $state(1);
  let langMeta = $state<LanguageMetadata | null>(null);
  let diagnostics = $state<Diagnostic[]>([]);
  let editorRef: { applyChanges: (changes: ReturnType<typeof editsForFix>) => void } | undefined =
    $state();

  let viewportEl: HTMLDivElement | undefined = $state();
  let building = $state(false);
  let errorMsg = $state<string | null>(null);
  let lastBuild = $state<BuildResponse | null>(null);
  let startupMs = $state<number | null>(null);
  let statusText = $state<string>('');

  let checkTimer: ReturnType<typeof setTimeout> | undefined;
  let draftTimer: ReturnType<typeof setInterval> | undefined;

  let renderer: THREE.WebGLRenderer | null = null;
  let scene: THREE.Scene | null = null;
  let camera: THREE.PerspectiveCamera | null = null;
  let controls: OrbitControls | null = null;
  let modelGroup: THREE.Group | null = null;
  let resizeObserver: ResizeObserver | null = null;
  let needsRender = false;
  let rafId = 0;

  const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  $effect(() => {
    document.documentElement.setAttribute('data-theme', theme);
  });

  $effect(() => {
    document.documentElement.setAttribute('data-reduced-motion', String(reducedMotion));
  });

  function isDarkActive(): boolean {
    if (theme === 'dark') return true;
    if (theme === 'light') return false;
    return typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  function syncSceneTheme(): void {
    if (!scene) return;
    scene.background = new THREE.Color(isDarkActive() ? 0x1d1a17 : 0xf3f4f2);
    scheduleRender();
  }

  function scheduleRender(): void {
    if (needsRender) return;
    needsRender = true;
    rafId = requestAnimationFrame(() => {
      needsRender = false;
      if (renderer && scene && camera) {
        renderer.render(scene, camera);
      }
    });
  }

  function initViewport(container: HTMLDivElement): void {
    const w = Math.max(container.clientWidth, 1);
    const h = Math.max(container.clientHeight, 1);
    const dark = isDarkActive();

    scene = new THREE.Scene();
    scene.background = new THREE.Color(dark ? 0x1d1a17 : 0xf3f4f2);

    camera = new THREE.PerspectiveCamera(40, w / h, 0.1, 5000);
    camera.up.set(0, 0, 1);
    camera.position.set(160, -180, 130);

    renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(w, h);
    container.appendChild(renderer.domElement);

    controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = false;
    controls.target.set(0, 0, 40);
    controls.update();
    controls.addEventListener('change', scheduleRender);

    const hemi = new THREE.HemisphereLight(0xffffff, dark ? 0x3b312a : 0xd0cbc4, 1.1);
    hemi.position.set(0, 0, 300);
    scene.add(hemi);

    const key = new THREE.DirectionalLight(0xfff4e6, 1.4);
    key.position.set(150, -120, 220);
    scene.add(key);

    const grid = new THREE.GridHelper(220, 22, dark ? 0x5c4f44 : 0xb8b0a6, dark ? 0x332c26 : 0xd8d3cc);
    grid.rotation.x = Math.PI / 2;
    scene.add(grid);

    modelGroup = new THREE.Group();
    scene.add(modelGroup);

    resizeObserver = new ResizeObserver(() => {
      if (!container || !renderer || !camera) return;
      const cw = Math.max(container.clientWidth, 1);
      const ch = Math.max(container.clientHeight, 1);
      camera.aspect = cw / ch;
      camera.updateProjectionMatrix();
      renderer.setSize(cw, ch);
      scheduleRender();
    });
    resizeObserver.observe(container);
    scheduleRender();
  }

  function frameModel(group: THREE.Group): void {
    if (!camera || !controls) return;
    const box = new THREE.Box3().setFromObject(group);
    if (box.isEmpty()) return;
    const size = new THREE.Vector3();
    const center = new THREE.Vector3();
    box.getSize(size);
    box.getCenter(center);

    const dist = Math.max(size.x, size.y, size.z, 10) * 1.9;
    controls.target.copy(center);
    camera.position.set(center.x + dist * 0.75, center.y - dist * 0.85, center.z + dist * 0.6);
    camera.near = Math.max(0.1, dist / 500);
    camera.far = dist * 20;
    camera.updateProjectionMatrix();
    controls.update();
    scheduleRender();
  }

  async function loadGlbBytes(bytes: ArrayBuffer, loader: GLTFLoader): Promise<THREE.Group> {
    return new Promise((resolve, reject) => {
      loader.parse(bytes, '', (gltf) => resolve(gltf.scene), reject);
    });
  }

  function handleSourceChange(next: string): void {
    source = next;
    bufferRev += 1;
    const rev = bufferRev;
    clearTimeout(checkTimer);
    checkTimer = setTimeout(() => {
      void runCheck(rev);
    }, 150);
  }

  async function runCheck(rev: number): Promise<void> {
    if (!isTauri()) return;
    try {
      const res = await invoke<CheckResponse>('check_buffer', {
        params: {
          path: activePath,
          rev,
          buffers: { [activePath]: source },
          lang: locale,
        },
      });
      if (!isCurrentRev(res.rev, bufferRev)) return;
      diagnostics = res.diagnostics;
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function saveFile(): Promise<void> {
    if (!isTauri() || activePath === 'untitled.sloth') return;
    try {
      const raw = restoreLineMeta(source, lineMeta);
      await invoke('write_text_file_atomic', { path: activePath, content: raw });
      savedSource = source;
      clearDraft(activePath);
      statusText = activePath;
    } catch (e) {
      errorMsg = String(e);
      problemsOpen = true;
    }
  }

  async function formatDocument(): Promise<void> {
    if (!isTauri()) return;
    try {
      const res = await invoke<TextTransformResponse>('format_buffer', {
        params: { path: activePath, source, lang: locale },
      });
      if (res.text && res.changed) {
        handleSourceChange(res.text);
      } else if (res.diagnostics.length > 0) {
        diagnostics = res.diagnostics;
        problemsOpen = true;
      }
    } catch (e) {
      errorMsg = String(e);
    }
  }

  function applySingleFix(fix: DiagFix): void {
    const changes = editsForFix(fix, activePath, source.length);
    if (changes.length > 0) {
      editorRef?.applyChanges(changes);
    }
  }

  function applyAllMachineFixes(): void {
    const changes = machineFixChanges(diagnostics, activePath, source.length);
    if (changes.length > 0) {
      editorRef?.applyChanges(changes);
    }
  }

  async function buildCurrent(): Promise<void> {
    if (building || !isTauri()) return;
    building = true;
    errorMsg = null;
    statusText = t(locale, 'app.building');
    const rev = bufferRev;
    try {
      const res = await invoke<BuildResponse>('build_buffer', {
        params: {
          path: activePath,
          rev,
          buffers: { [activePath]: source },
          options: { lang: locale },
        },
      });
      if (!isCurrentRev(res.rev, bufferRev)) return;
      lastBuild = res;
      diagnostics = res.diagnostics;
      if (modelGroup) {
        modelGroup.clear();
        const loader = new GLTFLoader();
        for (const part of res.parts) {
          if (!part.glb_path) continue;
          const raw = await invoke<ArrayBuffer>('read_glb', { glbPath: part.glb_path });
          modelGroup.add(await loadGlbBytes(raw, loader));
        }
        frameModel(modelGroup);
      }
      const tris = res.parts.reduce((acc, p) => acc + p.triangles, 0);
      statusText = `${res.parts.length} · ${tris.toLocaleString(locale)} tris · ${res.elapsed_ms.toFixed(0)} ms`;
    } catch (e) {
      errorMsg = String(e);
      statusText = t(locale, 'app.buildError');
      problemsOpen = true;
    } finally {
      building = false;
    }
  }

  function runCommand(id: string): void {
    switch (id) {
      case 'build.run':
        void buildCurrent();
        break;
      case 'file.export':
        exportOpen = true;
        break;
      case 'view.mode.simple':
        mode = 'simple';
        break;
      case 'view.mode.code':
        mode = 'code';
        break;
      case 'view.mode.view':
        mode = 'view';
        break;
      case 'view.toggleProblems':
        problemsOpen = !problemsOpen;
        break;
      case 'settings.toggleTheme':
        theme = isDarkActive() ? 'light' : 'dark';
        syncSceneTheme();
        break;
      case 'settings.toggleLang':
        locale = locale === 'it' ? 'en' : 'it';
        break;
      case 'settings.toggleMotion':
        reducedMotion = !reducedMotion;
        break;
      case 'palette.open':
        paletteOpen = true;
        break;
    }
  }

  function handleGlobalKeydown(e: KeyboardEvent): void {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      paletteOpen = !paletteOpen;
    } else if (mod && e.key.toLowerCase() === 'j') {
      e.preventDefault();
      problemsOpen = !problemsOpen;
    } else if (mod && e.key.toLowerCase() === 'e') {
      e.preventDefault();
      exportOpen = true;
    } else if (mod && e.key === 'Enter') {
      e.preventDefault();
      void buildCurrent();
    }
  }

  onMount(async () => {
    const t0 = performance.now();
    statusText = t(locale, 'app.ready');
    lineMeta = detectLineMeta(DEFAULT_SOURCE);
    source = normalizeForEditor(DEFAULT_SOURCE);
    savedSource = source;
    if (viewportEl) {
      initViewport(viewportEl);
    }
    startupMs = Math.round(performance.now() - t0);

    draftTimer = setInterval(() => {
      if (isDirty) saveDraft(activePath, source);
    }, 2000);

    if (isTauri()) {
      try {
        langMeta = await invoke<LanguageMetadata>('language_metadata');
      } catch (e) {
        errorMsg = String(e);
      }
      await buildCurrent();
    }
  });

  onDestroy(() => {
    clearTimeout(checkTimer);
    clearInterval(draftTimer);
    cancelAnimationFrame(rafId);
    resizeObserver?.disconnect();
    controls?.dispose();
    renderer?.dispose();
  });
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

<div class="shell">
  <header class="topbar">
    <div class="top-left">
      <Button variant="ghost" size="sm" ariaLabel={t(locale, 'app.menu')}>
        <Menu size={16} />
      </Button>
      <span class="file-name">
        {activePath}{#if isDirty} <span class="dirty-dot" title={t(locale, 'app.unsaved')}>•</span>{/if}
      </span>
    </div>

    <button type="button" class="palette-trigger" onclick={() => (paletteOpen = true)}>
      <Search size={14} />
      <span>{t(locale, 'app.searchPlaceholder')}</span>
      <kbd>Ctrl+K</kbd>
    </button>

    <div class="top-right">
      <div class="mode-switch" role="tablist" aria-label="Studio mode">
        <button type="button" role="tab" aria-selected={mode === 'simple'} class={{ active: mode === 'simple' }} onclick={() => (mode = 'simple')}>
          {t(locale, 'mode.simple')}
        </button>
        <button type="button" role="tab" aria-selected={mode === 'code'} class={{ active: mode === 'code' }} onclick={() => (mode = 'code')}>
          {t(locale, 'mode.code')}
        </button>
        <button type="button" role="tab" aria-selected={mode === 'view'} class={{ active: mode === 'view' }} onclick={() => (mode = 'view')}>
          {t(locale, 'mode.view')}
        </button>
      </div>

      <Button variant="ghost" size="sm" ariaLabel={t(locale, 'cmd.toggleTheme')} onclick={() => runCommand('settings.toggleTheme')}>
        {#if isDarkActive()}<Sun size={15} />{:else}<Moon size={15} />{/if}
      </Button>

      <Button variant="ghost" size="sm" ariaLabel={t(locale, 'cmd.toggleLang')} onclick={() => runCommand('settings.toggleLang')}>
        <Languages size={15} />
      </Button>

      <Button variant="primary" size="sm" onclick={() => (exportOpen = true)}>
        <Download size={14} />
        {t(locale, 'app.export')}
      </Button>
    </div>
  </header>

  <div class={{ workspace: true, 'mode-simple': mode === 'simple', 'mode-view': mode === 'view' }}>
    <nav class="rail" aria-label="Navigation">
      <button type="button" class={{ 'rail-btn': true, active: activeRail === 'files' }} aria-label={t(locale, 'sidebar.files')} title={t(locale, 'sidebar.files')} onclick={() => (activeRail = 'files')}>
        <Folder size={17} />
      </button>
      <button type="button" class={{ 'rail-btn': true, active: activeRail === 'examples' }} aria-label={t(locale, 'sidebar.examples')} title={t(locale, 'sidebar.examples')} onclick={() => (activeRail = 'examples')}>
        <LayoutGrid size={17} />
      </button>
      <button type="button" class={{ 'rail-btn': true, active: activeRail === 'library' }} aria-label={t(locale, 'sidebar.library')} title={t(locale, 'sidebar.library')} onclick={() => (activeRail = 'library')}>
        <BookOpen size={17} />
      </button>
      <button type="button" class={{ 'rail-btn': true, active: activeRail === 'help' }} aria-label={t(locale, 'sidebar.help')} title={t(locale, 'sidebar.help')} onclick={() => (activeRail = 'help')}>
        <HelpCircle size={17} />
      </button>
    </nav>

    {#if mode === 'code'}
      <section class="editor-pane" aria-label="Editor">
        <CodeEditor
          bind:this={editorRef}
          value={source}
          metadata={langMeta}
          onchange={handleSourceChange}
          onsave={() => void saveFile()}
          onformat={() => void formatDocument()}
        />
      </section>
    {/if}

    <section class="viewport-pane" aria-label="3D Viewport">
      <div class="viewport" bind:this={viewportEl}></div>
      <div class="viewport-toolbar">
        <Button variant="secondary" size="sm" onclick={() => void buildCurrent()} disabled={building}>
          {#if building}
            <RefreshCw size={13} class="spin" />
            {t(locale, 'app.building')}
          {:else}
            <Play size={13} />
            {t(locale, 'viewport.rebuild')}
          {/if}
        </Button>
      </div>
    </section>

    {#if mode !== 'view'}
      <aside class="right-panel" aria-label="Inspector">
        <div class="tabs" role="tablist">
          <button type="button" role="tab" aria-selected={rightTab === 'parameters'} class={{ active: rightTab === 'parameters' }} onclick={() => (rightTab = 'parameters')}>
            {t(locale, 'panel.parameters')}
          </button>
          <button type="button" role="tab" aria-selected={rightTab === 'inspect'} class={{ active: rightTab === 'inspect' }} onclick={() => (rightTab = 'inspect')}>
            {t(locale, 'panel.inspect')}
          </button>
          <button type="button" role="tab" aria-selected={rightTab === 'printability'} class={{ active: rightTab === 'printability' }} onclick={() => (rightTab = 'printability')}>
            {t(locale, 'panel.printability')}
          </button>
        </div>

        <div class="panel-body">
          {#if rightTab === 'inspect'}
            <div class="stat tabular"><span>{t(locale, 'stats.startup')}</span><strong>{startupMs ?? '—'} ms</strong></div>
            <div class="stat tabular">
              <span>{t(locale, 'stats.wasmCompiles')}</span>
              <strong class={{ ok: lastBuild?.wasm_compile_count === 1 }}>{lastBuild?.wasm_compile_count ?? '—'}</strong>
            </div>
            <div class="stat">
              <span>{t(locale, 'stats.wasmWarm')}</span>
              <strong>{#if lastBuild?.wasm_warm}<Flame size={13} /> {t(locale, 'stats.yes')}{:else}{t(locale, 'stats.no')}{/if}</strong>
            </div>
            {#if lastBuild}
              <div class="stat tabular"><span>{t(locale, 'stats.front')}</span><strong>{lastBuild.stats.front_ms.toFixed(1)} ms</strong></div>
              <div class="stat tabular"><span>{t(locale, 'stats.globals')}</span><strong>{lastBuild.stats.globals_ms.toFixed(1)} ms</strong></div>
              <div class="stat tabular"><span>{t(locale, 'stats.parts')}</span><strong>{lastBuild.stats.parts_ms.toFixed(1)} ms</strong></div>
              <div class="stat tabular"><span>{t(locale, 'stats.total')}</span><strong>{lastBuild.elapsed_ms.toFixed(1)} ms</strong></div>
              <div class="stat tabular"><span>{t(locale, 'stats.warningsErrors')}</span><strong>{lastBuild.warnings} / {lastBuild.errors}</strong></div>
            {/if}
          {:else}
            <p class="muted">{t(locale, 'panel.emptyProblems')}</p>
          {/if}
        </div>
      </aside>
    {/if}
  </div>

  <footer class="bottom">
    {#if problemsOpen}
      <div class="problems-drawer">
        {#if errorMsg}
          <p class="error">{errorMsg}</p>
        {/if}
        {#if diagnostics.length === 0 && !errorMsg}
          <p class="muted">{t(locale, 'panel.emptyProblems')}</p>
        {:else}
          <div class="diag-actions">
            <Button variant="secondary" size="sm" onclick={applyAllMachineFixes}>
              <Wrench size={12} /> Fix all (machine)
            </Button>
          </div>
          <ul class="diag-list">
            {#each diagnostics as d}
              <li class={['diag-item', d.severity]}>
                <div class="diag-main">
                  <span class="diag-code">{d.code}</span>
                  <span>{d.message}</span>
                  <span class="diag-loc tabular">{d.span.start.line}:{d.span.start.col}</span>
                </div>
                {#if d.fixes.length > 0}
                  <div class="diag-fixes">
                    {#each d.fixes as fix}
                      <Button variant="ghost" size="sm" onclick={() => applySingleFix(fix)}>
                        <Wrench size={12} /> {fix.description}
                      </Button>
                    {/each}
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
    <div class="statusbar tabular">
      <button type="button" class="problems-toggle" aria-label={t(locale, 'panel.toggleProblems')} onclick={() => (problemsOpen = !problemsOpen)}>
        {#if problemsOpen}<ChevronDown size={13} />{:else}<ChevronUp size={13} />{/if}
        {t(locale, 'panel.problems')} ({diagnostics.length})
      </button>
      <span>{statusText || t(locale, 'app.ready')}</span>
    </div>
  </footer>
</div>

<CommandPalette open={paletteOpen} {locale} onclose={() => (paletteOpen = false)} onrun={runCommand} />

<Dialog open={exportOpen} title={t(locale, 'export.title')} closeLabel={t(locale, 'dialog.close')} onclose={() => (exportOpen = false)}>
  <p>{t(locale, 'export.description')}</p>
  <label class="field">
    <span>{t(locale, 'export.formatLabel')}</span>
    <select bind:value={exportFormat}>
      <option value="3mf">3MF (recommended, with colors)</option>
      <option value="stl">STL</option>
      <option value="obj">OBJ</option>
      <option value="ply">PLY</option>
      <option value="glb">GLB</option>
      <option value="png">PNG</option>
    </select>
  </label>
  {#snippet footer()}
    <Button variant="secondary" onclick={() => (exportOpen = false)}>{t(locale, 'dialog.close')}</Button>
    <Button variant="primary" onclick={() => (exportOpen = false)}>{t(locale, 'export.confirm')} ({exportFormat.toUpperCase()})</Button>
  {/snippet}
</Dialog>

<style>
  .shell {
    display: grid;
    grid-template-rows: 44px 1fr auto;
    height: 100%;
    width: 100%;
  }
  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: 0 var(--space-2);
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }
  .top-left,
  .top-right {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .file-name {
    font-weight: 600;
    font-size: var(--text-sm);
  }
  .dirty-dot {
    color: var(--bark);
  }
  .palette-trigger {
    flex: 0 1 320px;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 5px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg);
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .palette-trigger span {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .palette-trigger kbd {
    font-family: var(--font-mono);
    font-size: 11px;
  }
  .mode-switch {
    display: inline-flex;
    padding: 2px;
    border-radius: var(--radius-control);
    background: var(--bg);
    border: 1px solid var(--border);
  }
  .mode-switch button {
    border: none;
    border-radius: 4px;
    padding: 3px 8px;
    font-size: var(--text-xs);
    background: transparent;
    color: var(--text-muted);
    transition: background var(--motion-fast), color var(--motion-fast);
  }
  .mode-switch button.active {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
  }
  .workspace {
    display: grid;
    grid-template-columns: 44px minmax(280px, 40%) 1fr 270px;
    min-height: 0;
    transition: grid-template-columns var(--motion-panel);
  }
  .workspace.mode-simple {
    grid-template-columns: 44px 1fr 300px;
  }
  .workspace.mode-view {
    grid-template-columns: 44px 1fr;
  }
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-2) 0;
    background: var(--surface);
    border-right: 1px solid var(--border);
  }
  .rail-btn {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-muted);
    transition: background var(--motion-fast), color var(--motion-fast);
  }
  .rail-btn.active,
  .rail-btn:hover {
    background: var(--surface-subtle);
    color: var(--text);
  }
  .editor-pane {
    background: var(--surface);
    border-right: 1px solid var(--border);
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .viewport-pane {
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  .viewport {
    width: 100%;
    height: 100%;
  }
  .viewport-toolbar {
    position: absolute;
    left: var(--space-3);
    bottom: var(--space-3);
    display: flex;
    gap: var(--space-2);
  }
  .right-panel {
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-left: 1px solid var(--border);
    min-width: 0;
    overflow: hidden;
  }
  .tabs {
    display: flex;
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    flex: 1;
    border: none;
    border-bottom: 2px solid transparent;
    background: transparent;
    padding: 8px 6px;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .tabs button.active {
    color: var(--bark);
    border-bottom-color: var(--bark);
    font-weight: 600;
  }
  .panel-body {
    padding: var(--space-3);
    overflow-y: auto;
    flex: 1;
  }
  .stat {
    display: flex;
    justify-content: space-between;
    padding: 5px 0;
    border-bottom: 1px solid var(--border);
  }
  .stat span {
    color: var(--text-muted);
  }
  .ok {
    color: var(--success);
  }
  .muted {
    color: var(--text-muted);
    margin: 0;
    font-size: var(--text-xs);
  }
  .error {
    color: var(--error);
    margin: 0 0 var(--space-2);
    white-space: pre-wrap;
    font-size: var(--text-xs);
  }
  .bottom {
    background: var(--surface);
    border-top: 1px solid var(--border);
  }
  .problems-drawer {
    max-height: 180px;
    overflow-y: auto;
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--border);
  }
  .diag-actions {
    margin-bottom: var(--space-2);
  }
  .diag-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .diag-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px 8px;
    border-radius: var(--radius-control);
    border-left: 3px solid var(--border);
    font-size: var(--text-xs);
  }
  .diag-item.error {
    border-left-color: var(--error);
    background: var(--error-bg);
  }
  .diag-item.warning {
    border-left-color: var(--warning);
    background: var(--warning-bg);
  }
  .diag-main {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .diag-code {
    font-family: var(--font-mono);
    font-weight: 600;
  }
  .diag-loc {
    margin-left: auto;
    color: var(--text-muted);
  }
  .diag-fixes {
    display: flex;
    gap: var(--space-1);
    flex-wrap: wrap;
  }
  .statusbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 26px;
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .problems-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    padding: 2px 6px;
    border-radius: 4px;
  }
  .problems-toggle:hover {
    background: var(--surface-subtle);
    color: var(--text);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin-top: var(--space-3);
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .field select {
    padding: 6px 8px;
    border-radius: var(--radius-control);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
  }
  :global(.spin) {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }
  @media (max-width: 1100px) {
    .workspace {
      grid-template-columns: 44px minmax(220px, 42%) 1fr;
    }
    .right-panel {
      display: none;
    }
  }
</style>
