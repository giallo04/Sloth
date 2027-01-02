<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { ask, open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
  import Tooltip from './lib/design/Tooltip.svelte';
  import { declaredPrinter, PRINTERS } from './lib/viewport/printers';
  import Splitter from './lib/layout/Splitter.svelte';
  import { clampPane, DEFAULT_PANES, loadPanes, savePanes, type PaneSizes } from './lib/layout/panes';
  import FilesPanel from './lib/project/FilesPanel.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWindow } from '@tauri-apps/api/window';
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
    Square,
    Flame,
    Wrench,
    Grid3x3,
    Scissors,
    CircleX,
    TriangleAlert,
  } from '@lucide/svelte';
  import Button from './lib/design/Button.svelte';
  import Dialog from './lib/design/Dialog.svelte';
  import CommandPalette from './lib/design/CommandPalette.svelte';
  import CodeEditor from './lib/editor/CodeEditor.svelte';
  import ParametersPanel from './lib/params/ParametersPanel.svelte';
  import GalleryModal from './lib/examples/GalleryModal.svelte';
  import LibraryModal from './lib/tools/LibraryModal.svelte';
  import HelpModal from './lib/tools/HelpModal.svelte';
  import { printabilityDiagnostics } from './lib/tools/helpers';
  import { GALLERY_TEMPLATES, type GalleryTemplate } from './lib/examples/gallery';
  import {
    buildSetOverrides,
    parseParams,
    writeParamToSource,
    type ParamDef,
  } from './lib/params/params';
  import Viewport3D, { type PartGlbPayload } from './lib/viewport/Viewport3D.svelte';
  import {
    AUTO_BUILD_DEBOUNCE_MS,
    shouldPauseAutoBuild,
    type CameraView,
    type SectionAxis,
  } from './lib/viewport/camera';
  import { editsForFix, isCurrentRev, machineFixChanges } from './lib/diagnostics/fixes';
  import {
    clearDraft,
    loadDraft,
    detectLineMeta,
    normalizeForEditor,
    restoreLineMeta,
    saveDraft,
    type FileLineMeta,
  } from './lib/project/fileMeta';
  import { detectLocale, t, type Locale } from './lib/i18n';
  import type {
    BuildResponse,
    CalibrateResponse,
    CheckResponse,
    DiagFix,
    Diagnostic,
    LanguageMetadata,
    TextTransformResponse,
    TokensResponse,
  } from './lib/protocol/types';

  type Mode = 'simple' | 'code' | 'view';
  type RightTab = 'parameters' | 'inspect' | 'printability';
  type Theme = 'system' | 'light' | 'dark';

  const DEFAULT_SOURCE = GALLERY_TEMPLATES[0].source;

  const PREFS_KEY = 'sloth-studio:prefs';
  function loadPrefs(): {
    theme?: Theme;
    locale?: Locale;
    mode?: Mode;
    folder?: string | null;
    recent?: string[];
    printer?: string;
    maxTriangles?: number;
    maxCells?: number;
  } {
    try {
      return JSON.parse(localStorage.getItem(PREFS_KEY) ?? '{}') ?? {};
    } catch {
      return {};
    }
  }
  const prefs = loadPrefs();
  let docId = $state(0);
  let printer = $state(prefs.printer && prefs.printer in PRINTERS ? prefs.printer : 'bambu-a1');
  let maxTriangles = $state(typeof prefs.maxTriangles === 'number' && prefs.maxTriangles >= 0 ? Math.floor(prefs.maxTriangles) : 0);
  let maxCells = $state(typeof prefs.maxCells === 'number' && prefs.maxCells >= 0 ? Math.floor(prefs.maxCells) : 0);
  let hiddenParts = $state<string[]>([]);
  let bounds = $state({ min: [-100, -100, 0], max: [100, 100, 150] });
  let recent = $state<string[]>(prefs.recent ?? []);

  let locale = $state<Locale>(prefs.locale ?? detectLocale());
  let theme = $state<Theme>(prefs.theme ?? 'dark');
  let panes = $state(loadPanes());
  let filesOpen = $state(false);
  let folder = $state<string | null>(prefs.folder ?? null);
  let folderFiles = $state<{ name: string; path: string }[]>([]);
  let onDisk = $state(false);
  let rebuildQueued = false;
  let cancelled = false;
  let reducedMotion = $state(false);
  let mode = $state<Mode>(prefs.mode ?? 'code');
  let rightTab = $state<RightTab>('parameters');
  let problemsOpen = $state(false);
  let paletteOpen = $state(false);
  let galleryOpen = $state(false);
  let libraryOpen = $state(false);
  let helpOpen = $state(false);
  let exportOpen = $state(false);
  let tokenCount = $state<number | null>(null);
  let exportFormat = $state<'3mf' | 'stl' | 'obj' | 'ply' | 'glb' | 'png'>('3mf');

  let activePath = $state(GALLERY_TEMPLATES[0].fileName);
  let source = $state(DEFAULT_SOURCE);
  let savedSource = $state(DEFAULT_SOURCE);
  let lineMeta = $state<FileLineMeta>({ hasBom: false, eol: '\n' });
  let isDirty = $derived(source !== savedSource);
  let bufferRev = $state(1);
  let parsedParams = $derived(parseParams(source));
  let paramValues = $state<Record<string, string | number | boolean>>({});
  let langMeta = $state<LanguageMetadata | null>(null);
  let diagnostics = $state<Diagnostic[]>([]);
  const modelPrinter = $derived(declaredPrinter(source));
  const activePrinter = $derived(modelPrinter ?? printer);
  let printFindings = $derived(printabilityDiagnostics(diagnostics));
  let errorCount = $derived(diagnostics.filter((d) => d.severity === 'error').length);
  let warningCount = $derived(diagnostics.filter((d) => d.severity === 'warning').length);
  let hasErrors = $derived(diagnostics.some((d) => d.severity === 'error'));
  let autoBuildPaused = $state(false);
  let editorRef: { applyChanges: (changes: ReturnType<typeof editsForFix>) => void; insertAtCursor: (text: string) => void; goTo: (line: number, col: number) => void } | undefined =
    $state();
  let viewportRef:
    | {
        loadParts: (parts: readonly PartGlbPayload[]) => Promise<void>;
        setView: (v: CameraView) => void;
        playLayerReveal: (durationMs?: number) => void;
      }
    | undefined = $state();

  let wireframe = $state(false);
  let sectionAxis = $state<SectionAxis>('none');
  let sectionOffset = $state(20);
  const axisIndex = $derived(sectionAxis === 'y' ? 1 : sectionAxis === 'z' ? 2 : 0);

  function cycleSection(): void {
    sectionAxis = sectionAxis === 'none' ? 'z' : sectionAxis === 'z' ? 'x' : sectionAxis === 'x' ? 'y' : 'none';
    sectionOffset = Math.round((bounds.min[axisIndex] + bounds.max[axisIndex]) / 2);
  }

  let building = $state(false);
  let errorMsg = $state<string | null>(null);
  let lastBuild = $state<BuildResponse | null>(null);
  let startupMs = $state<number | null>(null);
  let statusText = $state<string>('');
  let systemDark = $state(
    typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches,
  );
  let isDark = $derived(theme === 'dark' || (theme === 'system' && systemDark));

  let checkTimer: ReturnType<typeof setTimeout> | undefined;
  let buildTimer: ReturnType<typeof setTimeout> | undefined;
  let draftTimer: ReturnType<typeof setInterval> | undefined;

  const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  $effect(() => {
    document.documentElement.setAttribute('data-theme', theme);
  });

  $effect(() => {
    document.documentElement.setAttribute('data-reduced-motion', String(reducedMotion));
  });

  $effect(() => {
    const data = JSON.stringify({ theme, locale, mode, folder, recent, printer, maxTriangles, maxCells });
    try {
      localStorage.setItem(PREFS_KEY, data);
    } catch {
      // Storage unavailable: preferences are not kept.
    }
  });

  async function offerDraft(path: string): Promise<void> {
    const draft = loadDraft(path);
    if (!draft || !isTauri() || draft.content === source) return;
    const restore = await ask(t(locale, 'file.restoreDraft'), { title: 'Sloth Studio', kind: 'info' });
    if (activePath !== path) return;
    if (!restore) return clearDraft(path);
    source = draft.content;
    bufferRev += 1;
    docId += 1;
  }

  function handleSourceChange(next: string): void {
    source = next;
    if (next === savedSource) clearDraft(activePath);
    bufferRev += 1;
    const rev = bufferRev;
    clearTimeout(checkTimer);
    clearTimeout(buildTimer);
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
      if (res.errors === 0 && !autoBuildPaused) {
        clearTimeout(buildTimer);
        buildTimer = setTimeout(() => {
          void buildCurrent();
        }, AUTO_BUILD_DEBOUNCE_MS);
      }
    } catch (e) {
      errorMsg = String(e);
    }
  }

  function fail(e: unknown): void {
    errorMsg = String(e);
    problemsOpen = true;
  }

  function requireDesktop(): boolean {
    if (isTauri()) return true;
    statusText = t(locale, 'file.desktopOnly');
    return false;
  }

  async function confirmDiscard(): Promise<boolean> {
    if (!isDirty || !isTauri()) return true;
    const discard = await ask(t(locale, 'file.discard'), { title: 'Sloth Studio', kind: 'warning' });
    if (discard) clearDraft(activePath);
    return discard;
  }

  function openDocument(path: string, text: string, fromDisk: boolean): void {
    clearTimeout(checkTimer);
    clearTimeout(buildTimer);
    activePath = path;
    onDisk = fromDisk;
    ignoredDiskText = null;
    if (fromDisk) remember(path);
    lineMeta = detectLineMeta(text);
    source = normalizeForEditor(text);
    savedSource = source;
    paramValues = {};
    diagnostics = [];
    hiddenParts = [];
    lastBuild = null;
    errorMsg = null;
    autoBuildPaused = false;
    bufferRev += 1;
    docId += 1;
    void offerDraft(path).then(() => buildCurrent());
  }

  async function newFile(): Promise<void> {
    if (!(await confirmDiscard())) return;
    const tpl = GALLERY_TEMPLATES.find((g) => g.id === 'empty') ?? GALLERY_TEMPLATES[0];
    openDocument(tpl.fileName, tpl.source, false);
  }

  async function openPath(path: string): Promise<void> {
    if (path === activePath || !(await confirmDiscard())) return;
    try {
      openDocument(path, await invoke<string>('read_text_file', { path }), true);
    } catch (e) {
      recent = recent.filter((p) => p !== path);
      fail(e);
    }
  }

  async function pickFile(): Promise<void> {
    if (!requireDesktop()) return;
    try {
      const path = await openDialog({ filters: [{ name: 'Sloth', extensions: ['sloth'] }] });
      if (path) await openPath(path);
    } catch (e) {
      fail(e);
    }
  }

  async function refreshFolder(): Promise<void> {
    if (folder) folderFiles = await invoke('list_sloth_files', { dir: folder });
  }

  async function pickFolder(): Promise<void> {
    if (!requireDesktop()) return;
    try {
      const dir = await openDialog({ directory: true });
      if (!dir) return;
      folder = dir;
      filesOpen = true;
      await refreshFolder();
    } catch (e) {
      fail(e);
    }
  }

  async function saveFile(): Promise<void> {
    if (!requireDesktop()) return;
    try {
      let path: string | null = activePath;
      if (!onDisk) {
        path = await saveDialog({
          defaultPath: folder ? `${folder}/${activePath}` : activePath,
          filters: [{ name: 'Sloth', extensions: ['sloth'] }],
        });
      }
      if (!path) return;
      const snapshot = source;
      await invoke('write_text_file_atomic', { path, content: restoreLineMeta(snapshot, lineMeta) });
      clearDraft(activePath);
      activePath = path;
      onDisk = true;
      savedSource = snapshot;
      remember(path);
      statusText = `${t(locale, 'file.saved')}: ${path}`;
      await refreshFolder();
    } catch (e) {
      fail(e);
    }
  }

  async function migrateDocument(): Promise<void> {
    if (!isTauri()) return;
    try {
      const res = await invoke<TextTransformResponse>('migrate_buffer', {
        params: { path: activePath, source, lang: locale },
      });
      if (res.text && res.changed) {
        handleSourceChange(res.text);
        statusText = locale === 'it' ? 'Migrato a Sloth 2.0' : 'Migrated to Sloth 2.0';
      } else if (res.diagnostics.length > 0) {
        diagnostics = res.diagnostics;
        problemsOpen = true;
      }
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function openCalibration(): Promise<void> {
    if (!isTauri()) return;
    try {
      const res = await invoke<CalibrateResponse>('generate_calibrate', { printer: activePrinter });
      if (!(await confirmDiscard())) return;
      openDocument('calibrate.sloth', res.source, false);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function runEstimate(): Promise<void> {
    if (!isTauri()) return;
    try {
      const res = await invoke<BuildResponse>('estimate_buffer', {
        params: {
          path: activePath,
          rev: bufferRev,
          buffers: { [activePath]: source },
          options: { lang: locale, dry_run: true, set: buildSetOverrides(parsedParams, paramValues) },
        },
      });
      diagnostics = res.diagnostics;
      statusText = `${t(locale, 'stats.estimateDone')} (${res.elapsed_ms.toFixed(0)} ms)`;
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function refreshTokens(): Promise<void> {
    if (!isTauri()) return;
    try {
      const res = await invoke<TokensResponse>('tokens_buffer', {
        params: { path: activePath, source },
      });
      tokenCount = res.total;
    } catch {
      // Non-blocking stat.
    }
  }

  async function insertSnippet(snippet: string): Promise<void> {
    mode = 'code';
    await tick();
    editorRef?.insertAtCursor(snippet);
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

  async function jumpTo(d: Diagnostic): Promise<void> {
    mode = 'code';
    await tick();
    editorRef?.goTo(d.span.start.line, d.span.start.col);
  }

  /** Detects edits made by another program while the window was not focused. */
  let checkingDisk = false;
  let ignoredDiskText: string | null = null;
  async function checkDisk(): Promise<void> {
    if (!isTauri() || !onDisk || checkingDisk) return;
    checkingDisk = true;
    const path = activePath;
    try {
      const raw = await invoke<string>('read_text_file', { path });
      const text = normalizeForEditor(raw);
      if (path !== activePath || text === savedSource || text === ignoredDiskText) return;
      if (await ask(t(locale, 'file.changedOnDisk'), { title: 'Sloth Studio', kind: 'warning' })) {
        clearDraft(path);
        openDocument(path, raw, true);
      } else {
        ignoredDiskText = text;
      }
    } catch {
      // File moved or deleted: saving will recreate it.
    } finally {
      checkingDisk = false;
    }
  }

  function remember(path: string): void {
    recent = [path, ...recent.filter((p) => p !== path)].slice(0, 8);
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

  async function cancelBuild(): Promise<void> {
    if (!isTauri()) return;
    cancelled = true;
    rebuildQueued = false;
    await invoke('cancel_build');
    statusText = t(locale, 'build.cancelled');
  }

  function handleParamChange(name: string, val: string | number | boolean): void {
    paramValues = { ...paramValues, [name]: val };
    clearTimeout(buildTimer);
    buildTimer = setTimeout(() => {
      void buildCurrent();
    }, AUTO_BUILD_DEBOUNCE_MS);
  }

  function resetParams(): void {
    paramValues = {};
    void buildCurrent();
  }

  function writeParamBack(p: ParamDef, formatted: string): void {
    const next = writeParamToSource(source, p, formatted);
    const nextVals = { ...paramValues };
    delete nextVals[p.name];
    paramValues = nextVals;
    handleSourceChange(next);
  }

  async function loadTemplate(tpl: GalleryTemplate): Promise<void> {
    if (!(await confirmDiscard())) return;
    rightTab = 'parameters';
    openDocument(tpl.fileName, tpl.source, false);
  }

  async function runExport(): Promise<void> {
    if (hasErrors) {
      problemsOpen = true;
      exportOpen = false;
      return;
    }
    exportOpen = false;
    if (!isTauri()) {
      viewportRef?.playLayerReveal(700);
      return;
    }
    try {
      const outDir = await openDialog({ directory: true, defaultPath: folder ?? undefined });
      if (!outDir) return;
      const res = await invoke<BuildResponse>('build_buffer', {
        params: {
          out_dir: outDir,
          path: activePath,
          rev: bufferRev,
          buffers: { [activePath]: source },
          options: {
            lang: locale,
            exports: [exportFormat],
            set: buildSetOverrides(parsedParams, paramValues),
            max_triangles: maxTriangles > 0 ? maxTriangles : null,
            max_cells: maxCells > 0 ? maxCells : null,
          },
        },
      });
      lastBuild = res;
      diagnostics = res.diagnostics;
      if (res.errors > 0) {
        problemsOpen = true;
        return;
      }
      statusText = `${t(locale, 'export.done')} ${outDir}`;
      viewportRef?.playLayerReveal(700);
    } catch (e) {
      errorMsg = String(e);
      problemsOpen = true;
    }
  }

  async function buildCurrent(): Promise<void> {
    if (!isTauri()) return;
    if (building) {
      rebuildQueued = true;
      return;
    }
    building = true;
    cancelled = false;
    errorMsg = null;
    statusText = t(locale, 'app.building');
    const rev = bufferRev;
    try {
      const res = await invoke<BuildResponse>('build_buffer', {
        params: {
          path: activePath,
          rev,
          buffers: { [activePath]: source },
          options: {
            lang: locale,
            set: buildSetOverrides(parsedParams, paramValues),
            max_triangles: maxTriangles > 0 ? maxTriangles : null,
            max_cells: maxCells > 0 ? maxCells : null,
          },
        },
      });
      if (!isCurrentRev(res.rev, bufferRev)) return;
      lastBuild = res;
      diagnostics = res.diagnostics;
      autoBuildPaused = shouldPauseAutoBuild(res.elapsed_ms);

      const payloads: PartGlbPayload[] = [];
      for (const part of res.parts) {
        if (!part.glb_path) continue;
        const raw = await invoke<ArrayBuffer>('read_glb', { glbPath: part.glb_path });
        payloads.push({ name: part.name, bytes: raw, size_mm: part.size_mm });
      }
      if (payloads.length > 0) {
        await viewportRef?.loadParts(payloads);
      }
      const tris = res.parts.reduce((acc, p) => acc + p.triangles, 0);
      statusText = autoBuildPaused
        ? `${tris.toLocaleString(locale)} tris · ${res.elapsed_ms.toFixed(0)} ms · ${t(locale, 'build.manualHint')}`
        : `${res.parts.length} · ${tris.toLocaleString(locale)} tris · ${res.elapsed_ms.toFixed(0)} ms`;
    } catch (e) {
      if (!cancelled) {
        fail(e);
        statusText = t(locale, 'app.buildError');
      }
    } finally {
      building = false;
      if (rebuildQueued) {
        rebuildQueued = false;
        void buildCurrent();
      }
    }
  }

  function runCommand(id: string): void {
    switch (id) {
      case 'file.format':
        void formatDocument();
        break;
      case 'file.migrate':
        void migrateDocument();
        break;
      case 'file.calibrate':
        void openCalibration();
        break;
      case 'view.iso':
      case 'view.top':
      case 'view.front':
        viewportRef?.setView(id.slice(5) as CameraView);
        break;
      case 'view.wireframe':
        wireframe = !wireframe;
        break;
      case 'view.files':
        filesOpen = !filesOpen;
        break;
      case 'file.new':
        void newFile();
        break;
      case 'file.open':
        void pickFile();
        break;
      case 'file.openFolder':
        void pickFolder();
        break;
      case 'file.save':
        void saveFile();
        break;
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
        theme = isDark ? 'light' : 'dark';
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
    // The editor handles its own shortcuts first.
    if (e.defaultPrevented) return;
    const fileKey = mod ? { s: 'file.save', o: 'file.open', n: 'file.new' }[e.key.toLowerCase()] : undefined;
    if (fileKey) {
      e.preventDefault();
      runCommand(fileKey);
    } else if (mod && e.key.toLowerCase() === 'k') {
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

  onMount(() => {
    const t0 = performance.now();
    statusText = t(locale, 'app.ready');
    lineMeta = detectLineMeta(DEFAULT_SOURCE);
    source = normalizeForEditor(DEFAULT_SOURCE);
    savedSource = source;
    startupMs = Math.round(performance.now() - t0);

    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onMq = (e: MediaQueryListEvent) => (systemDark = e.matches);
    mq.addEventListener('change', onMq);

    draftTimer = setInterval(() => {
      if (isDirty) saveDraft(activePath, source);
    }, 2000);

    if (isTauri()) {
      void (async () => {
        try {
          langMeta = await invoke<LanguageMetadata>('language_metadata');
        } catch (e) {
          errorMsg = String(e);
        }
        try {
          await refreshFolder();
        } catch {
          folder = null;
        }
        try {
          const path = await invoke<string | null>('startup_file');
          if (path) {
            openDocument(path, await invoke<string>('read_text_file', { path }), true);
            return;
          }
        } catch (e) {
          fail(e);
        }
        openDocument(activePath, DEFAULT_SOURCE, false);
      })();
    }

    const unlisten = isTauri()
      ? getCurrentWindow().onCloseRequested(async (event) => {
          if (!(await confirmDiscard())) event.preventDefault();
        })
      : undefined;

    return () => {
      void unlisten?.then((off) => off());
      mq.removeEventListener('change', onMq);
    };
  });

  function resize(pane: keyof PaneSizes, value: number): void {
    panes[pane] = clampPane(pane, value);
    savePanes($state.snapshot(panes));
  }

  onDestroy(() => {
    clearTimeout(checkTimer);
    clearTimeout(buildTimer);
    clearInterval(draftTimer);
  });
</script>

<svelte:window onkeydown={handleGlobalKeydown} onfocus={() => void checkDisk()} />

<div class="shell">
  <header class="topbar">
    <div class="top-left">
      <Button variant="ghost" size="sm" ariaLabel={t(locale, 'app.menu')} onclick={() => (paletteOpen = true)}>
        <Menu size={16} />
      </Button>
      <span class="file-name">
        {activePath}{#if isDirty} <span class="dirty-dot" title={t(locale, 'app.unsaved')}>•</span>{/if}
      </span>
    </div>

    <button type="button" class="palette-trigger" data-tip={t(locale, 'cmd.openPalette')} onclick={() => (paletteOpen = true)}>
      <Search size={14} />
      <span>{t(locale, 'app.searchPlaceholder')}</span>
      <kbd>Ctrl+K</kbd>
    </button>

    <div class="top-right">
      <div class="mode-switch" role="tablist" aria-label="Studio mode">
        <button type="button" role="tab" aria-selected={mode === 'simple'} data-tip={t(locale, 'cmd.modeSimple')} class={{ active: mode === 'simple' }} onclick={() => (mode = 'simple')}>{t(locale, 'mode.simple')}</button>
        <button type="button" role="tab" aria-selected={mode === 'code'} data-tip={t(locale, 'cmd.modeCode')} class={{ active: mode === 'code' }} onclick={() => (mode = 'code')}>{t(locale, 'mode.code')}</button>
        <button type="button" role="tab" aria-selected={mode === 'view'} data-tip={t(locale, 'cmd.modeView')} class={{ active: mode === 'view' }} onclick={() => (mode = 'view')}>{t(locale, 'mode.view')}</button>
      </div>
      <Button variant="ghost" size="sm" ariaLabel={t(locale, 'cmd.toggleTheme')} onclick={() => runCommand('settings.toggleTheme')}>
        {#if isDark}<Sun size={15} />{:else}<Moon size={15} />{/if}
      </Button>
      <Button variant="ghost" size="sm" ariaLabel={t(locale, 'cmd.toggleLang')} onclick={() => runCommand('settings.toggleLang')}>
        <Languages size={15} />
      </Button>
      <Button variant="primary" size="sm" title={`${t(locale, 'cmd.export')} (Ctrl+E)`} onclick={() => { exportOpen = true; }}>
        <Download size={14} />
        {t(locale, 'app.export')}
      </Button>
    </div>
  </header>

  <div class={{ workspace: true, 'mode-simple': mode === 'simple', 'mode-view': mode === 'view' }}>
    <nav class="rail" aria-label="Navigation">
      <button type="button" class={{ 'rail-btn': true, active: filesOpen }} aria-label={t(locale, 'sidebar.files')} data-tip={t(locale, 'sidebar.files')} onclick={() => (filesOpen = !filesOpen)}><Folder size={17} /></button>
      <button type="button" class={{ 'rail-btn': true, active: galleryOpen }} aria-label={t(locale, 'sidebar.examples')} data-tip={t(locale, 'sidebar.examples')} onclick={() => { galleryOpen = true; }}><LayoutGrid size={17} /></button>
      <button type="button" class={{ 'rail-btn': true, active: libraryOpen }} aria-label={t(locale, 'sidebar.library')} data-tip={t(locale, 'sidebar.library')} onclick={() => { libraryOpen = true; }}><BookOpen size={17} /></button>
      <button type="button" class={{ 'rail-btn': true, active: helpOpen }} aria-label={t(locale, 'sidebar.help')} data-tip={t(locale, 'sidebar.help')} onclick={() => { helpOpen = true; }}><HelpCircle size={17} /></button>
    </nav>

    {#if filesOpen}
      <aside class="files-pane" style="width: {panes.files}px" aria-label={t(locale, 'sidebar.files')}>
        <FilesPanel {locale} {recent} {folder} files={folderFiles} {activePath} onnew={() => void newFile()} onopen={() => void pickFile()} onfolder={() => void pickFolder()} onsave={() => void saveFile()} onpick={(p) => void openPath(p)} />
      </aside>
      <Splitter axis="x" value={panes.files} label={t(locale, 'layout.resize')} onresize={(v) => resize('files', v)} onreset={() => resize('files', DEFAULT_PANES.files)} />
    {/if}

    {#if mode === 'code'}
      <section class="editor-pane" style="width: {panes.editor}px" aria-label="Editor">
        {#key docId}
        <CodeEditor
          bind:this={editorRef}
          value={source}
          metadata={langMeta}
          onchange={handleSourceChange}
          {diagnostics}
          {activePath}
          onsave={() => void saveFile()}
          onformat={() => void formatDocument()}
        />
        {/key}
      </section>
      <Splitter axis="x" value={panes.editor} label={t(locale, 'layout.resize')} onresize={(v) => resize('editor', v)} onreset={() => resize('editor', DEFAULT_PANES.editor)} />
    {/if}

    {#if mode === 'simple'}
      <aside class="guide" aria-label={t(locale, 'mode.simple')}>
        <h2>{t(locale, 'guide.step1')}</h2>
        <Button onclick={() => (galleryOpen = true)}>{t(locale, 'sidebar.examples')}</Button>
        <Button onclick={() => void pickFile()}>{t(locale, 'file.open')}</Button>
        <h2>{t(locale, 'guide.step2')}</h2>
        <p class="muted">{t(locale, 'guide.params')}</p>
        <h2>{t(locale, 'guide.step3')}</h2>
        <Button variant="primary" disabled={hasErrors} onclick={() => (exportOpen = true)}>{t(locale, 'app.export')}</Button>
        {#if hasErrors}<p class="error">{t(locale, 'export.blocked')}</p>{/if}
      </aside>
    {/if}

    <section class="viewport-pane" aria-label="3D Viewport">
      <Viewport3D
        bind:this={viewportRef}
        dark={isDark}
        bed={PRINTERS[activePrinter]}
        hidden={hiddenParts}
        onbounds={(min, max) => (bounds = { min, max })}
        {locale}
        {reducedMotion}
        outdated={hasErrors}
        {wireframe}
        {sectionAxis}
        {sectionOffset}
      />
      {#if building}<div class="progress" aria-hidden="true"></div>{/if}
      <div class="viewport-toolbar">
        {#if building}
          <Button variant="secondary" size="sm" onclick={() => void cancelBuild()}>
            <Square size={12} /> {t(locale, 'build.cancel')}
          </Button>
        {:else}
          <Button variant="secondary" size="sm" title={t(locale, 'build.rebuildTip')} onclick={() => void buildCurrent()}>
            <Play size={13} /> {t(locale, 'viewport.rebuild')}
          </Button>
        {/if}
        <span class="sep"></span>
        <Button variant="secondary" size="sm" title={t(locale, 'view.iso')} onclick={() => viewportRef?.setView('iso')}>Iso</Button>
        <Button variant="secondary" size="sm" title={t(locale, 'view.top')} onclick={() => viewportRef?.setView('top')}>{locale === 'it' ? 'Alto' : 'Top'}</Button>
        <Button variant="secondary" size="sm" title={t(locale, 'view.front')} onclick={() => viewportRef?.setView('front')}>{locale === 'it' ? 'Fronte' : 'Front'}</Button>
        <span class="sep"></span>
        <Button variant="secondary" size="sm" ariaLabel={t(locale, 'view.wireframe')} pressed={wireframe} onclick={() => (wireframe = !wireframe)}>
          <Grid3x3 size={13} />
        </Button>
        <Button
          variant="secondary"
          size="sm"
          ariaLabel={t(locale, 'view.sectionAxis')}
          pressed={sectionAxis !== 'none'}
          onclick={cycleSection}
        >
          <Scissors size={13} /> {sectionAxis === 'none' ? '' : sectionAxis.toUpperCase()}
        </Button>
        {#if sectionAxis !== 'none'}
          <input class="section-slider" type="range" min={Math.floor(bounds.min[axisIndex])} max={Math.ceil(bounds.max[axisIndex])} bind:value={sectionOffset} aria-label="Section offset" data-tip={t(locale, 'viewport.section')} />
        {/if}
      </div>
    </section>

    {#if mode !== 'view'}
      <Splitter axis="x" value={panes.inspector} direction={-1} label={t(locale, 'layout.resize')} onresize={(v) => resize('inspector', v)} onreset={() => resize('inspector', DEFAULT_PANES.inspector)} />
      <aside class="right-panel" style="width: {panes.inspector}px" aria-label="Inspector">
        {#if mode !== 'simple'}
        <div class="tabs" role="tablist">
          <button type="button" role="tab" aria-selected={rightTab === 'parameters'} data-tip={t(locale, 'panel.parameters')} class={{ active: rightTab === 'parameters' }} onclick={() => (rightTab = 'parameters')}>{t(locale, 'panel.parameters')}</button>
          <button type="button" role="tab" aria-selected={rightTab === 'inspect'} data-tip={t(locale, 'panel.inspect')} class={{ active: rightTab === 'inspect' }} onclick={() => (rightTab = 'inspect')}>{t(locale, 'panel.inspect')}</button>
          <button type="button" role="tab" aria-selected={rightTab === 'printability'} data-tip={t(locale, 'panel.printability')} class={{ active: rightTab === 'printability' }} onclick={() => (rightTab = 'printability')}>{t(locale, 'panel.printability')}</button>
        </div>

        {/if}

        <div class="panel-body">
          {#if mode === 'simple' || rightTab === 'parameters'}
            <ParametersPanel
              {locale}
              params={parsedParams}
              values={paramValues}
              onchange={handleParamChange}
              onreset={resetParams}
              onwrite={writeParamBack}
            />
          {:else if rightTab === 'inspect'}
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
            <div class="stat tabular"><span>Token</span><strong>{tokenCount ?? '—'}</strong></div>
            <div style="margin-top: 10px; display: flex; gap: 6px; flex-wrap: wrap;">
              <Button variant="secondary" size="sm" title={t(locale, 'stats.tokensTip')} onclick={() => void refreshTokens()}>{t(locale, 'stats.tokens')}</Button>
              <Button variant="secondary" size="sm" title={t(locale, 'stats.estimateTip')} onclick={() => void runEstimate()}>{t(locale, 'stats.estimate')}</Button>
            </div>
          {:else if rightTab === 'printability'}
            <label class="field printer">
              <span>{t(locale, 'print.printer')}</span>
              <select value={activePrinter} disabled={!!modelPrinter} onchange={(e) => (printer = e.currentTarget.value)}>
                {#each Object.entries(PRINTERS) as [name, v] (name)}
                  <option value={name}>{name} ({v.x}×{v.y}×{v.z})</option>
                {/each}
              </select>
            </label>
            {#if modelPrinter}<p class="muted">{t(locale, 'print.fromModel')}</p>{/if}
            <h3>{t(locale, 'limits.title')}</h3>
            <label class="field printer">
              <span>{t(locale, 'limits.maxTriangles')}</span>
              <input
                type="number"
                min="0"
                step="100000"
                value={maxTriangles}
                onchange={(e) => (maxTriangles = Math.max(0, Math.floor(Number(e.currentTarget.value) || 0)))}
              />
            </label>
            <label class="field printer">
              <span>{t(locale, 'limits.maxCells')}</span>
              <input
                type="number"
                min="0"
                step="1000000"
                value={maxCells}
                onchange={(e) => (maxCells = Math.max(0, Math.floor(Number(e.currentTarget.value) || 0)))}
              />
            </label>
            <p class="muted">{t(locale, 'limits.hint')}</p>
            {#if lastBuild}
              <h3>{t(locale, 'stats.parts')}</h3>
              {#each lastBuild.parts as part (part.name)}
                <label class="part">
                  <input type="checkbox" checked={!hiddenParts.includes(part.name)} onchange={() => (hiddenParts = hiddenParts.includes(part.name) ? hiddenParts.filter((n) => n !== part.name) : [...hiddenParts, part.name])} />
                  <span>{part.name}</span>
                  <span class="muted tabular">{part.size_mm.map((n) => n.toFixed(1)).join(' × ')} mm</span>
                </label>
              {/each}
            {/if}
            {#if printFindings.length === 0}
              <p class="muted">{t(locale, 'panel.emptyProblems')}</p>
            {:else}
              <ul class="diag-list">
                {#each printFindings as f}
                  <li class={['diag-item', f.severity]}>
                    <div class="diag-main">
                      <span class="diag-code">{f.code}</span>
                      <span>{f.message}</span>
                    </div>
                  </li>
                {/each}
              </ul>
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
      <Splitter axis="y" value={panes.problems} direction={-1} label={t(locale, 'layout.resize')} onresize={(v) => resize('problems', v)} onreset={() => resize('problems', DEFAULT_PANES.problems)} />
      <div class="problems-drawer" style="height: {panes.problems}px">
        {#if errorMsg}<p class="error">{errorMsg}</p>{/if}
        {#if diagnostics.length === 0 && !errorMsg}
          <p class="muted">{t(locale, 'panel.emptyProblems')}</p>
        {:else}
          {#if machineFixChanges(diagnostics, activePath, source.length).length > 0}
          <div class="diag-actions">
            <Button variant="secondary" size="sm" onclick={applyAllMachineFixes}>
              <Wrench size={12} /> {t(locale, 'diag.fixAll')}
            </Button>
          </div>
          {/if}
          <ul class="diag-list">
            {#each diagnostics as d}
              <li class={['diag-item', d.severity]}>
                <button type="button" class="diag-main diag-jump" onclick={() => void jumpTo(d)}>
                  <span class="diag-code">{d.code}</span>
                  <span>{d.message}</span>
                  <span class="diag-loc tabular">{d.span.start.line}:{d.span.start.col}</span>
                </button>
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
      <button type="button" class="problems-toggle" data-tip={`${t(locale, 'panel.toggleProblems')} (Ctrl+J)`} aria-label={t(locale, 'panel.toggleProblems')} onclick={() => (problemsOpen = !problemsOpen)}>
        {#if problemsOpen}<ChevronDown size={13} />{:else}<ChevronUp size={13} />{/if}
        {t(locale, 'panel.problems')}
        <span class={{ badge: true, error: errorCount > 0 }}>{errorCount} <CircleX size={12} /></span>
        <span class={{ badge: true, warning: warningCount > 0 }}>{warningCount} <TriangleAlert size={12} /></span>
      </button>
      <span class="status" role="status"><span class={{ dot: true, busy: building, bad: hasErrors || !!errorMsg }}></span>{statusText || t(locale, 'app.ready')}</span>
    </div>
  </footer>
</div>

<Tooltip />

<CommandPalette open={paletteOpen} {locale} onclose={() => (paletteOpen = false)} onrun={runCommand} />

<GalleryModal open={galleryOpen} {locale} onclose={() => (galleryOpen = false)} onselect={(tpl) => void loadTemplate(tpl)} />

<LibraryModal
  open={libraryOpen}
  {locale}
  metadata={langMeta}
  onclose={() => (libraryOpen = false)}
  oninsert={(s) => void insertSnippet(s)}
/>

<HelpModal
  open={helpOpen}
  {locale}
  lastError={errorMsg}
  diagCount={diagnostics.length}
  onclose={() => (helpOpen = false)}
  oncalibrate={() => void openCalibration()}
  onmigrate={() => void migrateDocument()}
/>

<Dialog open={exportOpen} title={t(locale, 'export.title')} closeLabel={t(locale, 'dialog.close')} onclose={() => (exportOpen = false)}>
  {#if hasErrors}
    <p class="error">{t(locale, 'export.blocked')}</p>
  {:else}
    <p>{t(locale, 'export.description')}</p>
    <label class="field">
      <span>{t(locale, 'export.formatLabel')}</span>
      <select bind:value={exportFormat}>
        <option value="3mf">{t(locale, 'export.format3mf')}</option>
        <option value="stl">STL</option>
        <option value="obj">OBJ</option>
        <option value="ply">PLY</option>
        <option value="glb">GLB</option>
        <option value="png">PNG</option>
      </select>
    </label>
  {/if}
  {#snippet footer()}
    <Button variant="secondary" onclick={() => (exportOpen = false)}>{t(locale, 'dialog.close')}</Button>
    <Button variant="primary" disabled={hasErrors} onclick={() => void runExport()}>{t(locale, 'export.confirm')} ({exportFormat.toUpperCase()})</Button>
  {/snippet}
</Dialog>

<style>
  .shell { display: grid; grid-template-rows: 44px 1fr auto; height: 100%; width: 100%; }
  .topbar { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); padding: 0 var(--space-2); background: var(--surface); border-bottom: 1px solid var(--border); }
  .top-left, .top-right { display: flex; align-items: center; gap: var(--space-2); }
  .file-name { font-weight: 600; font-size: var(--text-sm); }
  .dirty-dot { color: var(--accent-strong); }
  .palette-trigger { flex: 0 1 320px; display: flex; align-items: center; gap: var(--space-2); padding: 5px 10px; border: 1px solid var(--border); border-radius: var(--radius-control); background: var(--bg); color: var(--text-muted); font-size: var(--text-xs); }
  .palette-trigger span { flex: 1; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .palette-trigger kbd { font-family: var(--font-mono); font-size: 11px; }
  .mode-switch { display: inline-flex; padding: 2px; border-radius: var(--radius-control); background: var(--bg); border: 1px solid var(--border); }
  .mode-switch button { border: none; border-radius: 4px; padding: 3px 8px; font-size: var(--text-xs); background: transparent; color: var(--text-muted); transition: background var(--motion-fast), color var(--motion-fast); }
  .mode-switch button.active { background: var(--surface); color: var(--text); font-weight: 600; }
  .workspace { display: flex; min-height: 0; min-width: 0; overflow: hidden; }
  .rail { flex: 0 0 44px; display: flex; flex-direction: column; align-items: center; gap: var(--space-1); padding: var(--space-2) 0; background: var(--surface); border-right: 1px solid var(--border); }
  .rail-btn { width: 32px; height: 32px; display: grid; place-items: center; border: none; border-radius: var(--radius-control); background: transparent; color: var(--text-muted); transition: background var(--motion-fast), color var(--motion-fast); }
  .rail-btn.active, .rail-btn:hover { background: var(--surface-subtle); color: var(--text); }
  .files-pane { flex: 0 1 auto; min-width: 140px; overflow-y: auto; padding: var(--space-2); background: var(--surface); }
  .editor-pane { flex: 0 1 auto; background: var(--surface); min-width: 180px; min-height: 0; overflow: hidden; }
  .viewport-pane { flex: 1 1 0; overflow: hidden; position: relative; min-width: 240px; min-height: 0; }
  .viewport-toolbar { position: absolute; left: var(--space-3); bottom: var(--space-3); display: flex; align-items: center; gap: var(--space-1); flex-wrap: wrap; }
  .section-slider { width: 100px; accent-color: var(--accent-strong); }
  .right-panel { flex: 0 1 auto; display: flex; flex-direction: column; background: var(--surface); min-width: 200px; overflow: hidden; }
  .tabs { display: flex; border-bottom: 1px solid var(--border); }
  .tabs button { flex: 1; border: none; border-bottom: 2px solid transparent; background: transparent; padding: 8px 6px; font-size: var(--text-xs); color: var(--text-muted); }
  .tabs button.active { color: var(--accent-strong); border-bottom-color: var(--accent-strong); font-weight: 600; }
  .panel-body { padding: var(--space-3); overflow-y: auto; flex: 1; }
  .stat { display: flex; justify-content: space-between; padding: 5px 0; border-bottom: 1px solid var(--border); }
  .stat span { color: var(--text-muted); }
  .ok { color: var(--success); }
  .muted { color: var(--text-muted); margin: 0; font-size: var(--text-xs); }
  .error { color: var(--error); margin: 0 0 var(--space-2); white-space: pre-wrap; font-size: var(--text-xs); }
  .bottom { background: var(--surface); border-top: 1px solid var(--border); }
  .problems-drawer { max-height: 60vh; overflow-y: auto; padding: var(--space-2) var(--space-3); border-bottom: 1px solid var(--border); }
  .diag-actions { margin-bottom: var(--space-2); }
  .diag-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .diag-item { display: flex; flex-direction: column; gap: 2px; padding: 4px 8px; border-radius: var(--radius-control); border-left: 3px solid var(--border); font-size: var(--text-xs); }
  .diag-item.error { border-left-color: var(--error); background: var(--error-bg); }
  .diag-item.warning { border-left-color: var(--warning); background: var(--warning-bg); }
  .diag-main { display: flex; align-items: center; gap: var(--space-2); }
  .diag-jump { width: 100%; border: none; background: transparent; padding: 0; text-align: left; }
  .diag-jump:hover { text-decoration: underline; }
  .diag-code { font-family: var(--font-mono); font-weight: 600; }
  .diag-loc { margin-left: auto; color: var(--text-muted); }
  .diag-fixes { display: flex; gap: var(--space-1); flex-wrap: wrap; }
  .statusbar { display: flex; align-items: center; justify-content: space-between; height: 26px; padding: 0 var(--space-2); font-size: var(--text-xs); color: var(--text-muted); }
  .problems-toggle { display: inline-flex; align-items: center; gap: 4px; border: none; background: transparent; color: var(--text-muted); padding: 2px 6px; border-radius: 4px; }
  .problems-toggle:hover { background: var(--surface-subtle); color: var(--text); }
  .guide { flex: 0 0 220px; display: flex; flex-direction: column; gap: var(--space-2); padding: var(--space-3); overflow-y: auto; background: var(--surface); border-right: 1px solid var(--border); }
  .guide h2, h3 { margin: var(--space-3) 0 0; font-size: var(--text-sm); }
  .part { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 4px 0; font-size: var(--text-xs); }
  .printer { margin: 0 0 var(--space-2); }
  .field { display: flex; flex-direction: column; gap: var(--space-1); margin-top: var(--space-3); font-size: var(--text-xs); color: var(--text-muted); }
  .field select { padding: 6px 8px; border-radius: var(--radius-control); border: 1px solid var(--border); background: var(--surface); color: var(--text); }

  /* Studio polish */
  .viewport-toolbar { left: 50%; transform: translateX(-50%); width: max-content; max-width: calc(100% - 24px); justify-content: center; padding: var(--space-1); border: 1px solid var(--border); border-radius: var(--radius-dialog); background: color-mix(in srgb, var(--surface) 88%, transparent); backdrop-filter: blur(8px); box-shadow: var(--shadow-popover); }
  .viewport-toolbar :global(.sl-btn-secondary:not([aria-pressed='true'])) { border-color: transparent; background: transparent; }
  .viewport-toolbar :global(.sl-btn-secondary:hover) { background: var(--surface-subtle); }
  .sep { width: 1px; height: 18px; background: var(--border); }
  .progress { position: absolute; inset: 0 0 auto; height: 2px; background: linear-gradient(90deg, transparent, var(--accent-strong), transparent) no-repeat; background-size: 40% 100%; animation: slide 1.1s linear infinite; }
  @keyframes slide { from { background-position: -70% 0; } to { background-position: 170% 0; } }
  .rail-btn { position: relative; }
  .rail-btn.active::before { content: ''; position: absolute; left: -6px; top: 7px; bottom: 7px; width: 2px; border-radius: 2px; background: var(--accent-strong); }
  .mode-switch button:hover, .tabs button:hover { color: var(--text); }
  .mode-switch button.active { background: var(--surface-subtle); }
  .palette-trigger:hover { border-color: var(--accent-strong); color: var(--text); }
  .palette-trigger kbd { padding: 0 4px; border: 1px solid var(--border); border-radius: 4px; }
  .stat strong { font-weight: 600; }
  .badge { display: inline-flex; align-items: center; gap: 2px; }
  .badge.error { color: var(--error); margin: 0; }
  .badge.warning { color: var(--warning); }
  .status { display: inline-flex; align-items: center; gap: 6px; min-width: 0; white-space: nowrap; overflow: hidden; }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--success); flex: none; }
  .dot.busy { background: var(--warning); }
  .dot.bad { background: var(--error); }
  @media (max-width: 900px) { .palette-trigger { flex: 0 0 auto; } .palette-trigger span, .palette-trigger kbd { display: none; } }
  :global([data-reduced-motion='true']) .progress { animation: none; background-size: 100% 100%; }
  @media (prefers-reduced-motion: reduce) { .progress { animation: none; background-size: 100% 100%; } }
</style>
