<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import * as THREE from 'three';
  import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
  import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
  import { Box, Play, Flame, RefreshCw } from '@lucide/svelte';

  interface BuiltPartInfo {
    name: string;
    glb_path: string;
    triangles: number;
    size_mm: [number, number, number];
    volume_mm3: number;
  }

  interface BuildResponse {
    parts: BuiltPartInfo[];
    elapsed_ms: number;
    front_ms: number;
    globals_ms: number;
    parts_ms: number;
    wasm_compile_count: number;
    wasm_warm: boolean;
    errors: number;
    warnings: number;
  }

  let viewportEl: HTMLDivElement | undefined = $state();
  let status = $state('Pronto');
  let building = $state(false);
  let errorMsg = $state<string | null>(null);
  let lastBuild = $state<BuildResponse | null>(null);
  let buildHistory = $state<Array<{ label: string; elapsed_ms: number; wasm_compile_count: number }>>([]);
  let startupMs = $state<number | null>(null);

  let renderer: THREE.WebGLRenderer | null = null;
  let scene: THREE.Scene | null = null;
  let camera: THREE.PerspectiveCamera | null = null;
  let controls: OrbitControls | null = null;
  let modelGroup: THREE.Group | null = null;
  let resizeObserver: ResizeObserver | null = null;
  let needsRender = false;
  let rafId = 0;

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

    scene = new THREE.Scene();
    const isDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    scene.background = new THREE.Color(isDark ? 0x1d1a17 : 0xf3f4f2);

    // Z-up coordinate system (matches Sloth / 3D printing bed)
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

    // Lighting
    const hemi = new THREE.HemisphereLight(0xffffff, isDark ? 0x3b312a : 0xd0cbc4, 1.1);
    hemi.position.set(0, 0, 300);
    scene.add(hemi);

    const key = new THREE.DirectionalLight(0xfff4e6, 1.4);
    key.position.set(150, -120, 220);
    scene.add(key);

    const rim = new THREE.DirectionalLight(0xdbe8ff, 0.5);
    rim.position.set(-140, 160, 120);
    scene.add(rim);

    // Build plate grid (220 x 220 mm, Z = 0)
    const grid = new THREE.GridHelper(220, 22, isDark ? 0x5c4f44 : 0xb8b0a6, isDark ? 0x332c26 : 0xd8d3cc);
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

    const maxDim = Math.max(size.x, size.y, size.z, 10);
    const dist = maxDim * 1.9;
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

  async function buildExample(): Promise<void> {
    if (building) return;
    building = true;
    errorMsg = null;
    status = 'Compilazione di examples/mech_statue.sloth...';
    try {
      const res = await invoke<BuildResponse>('build_example', {
        relPath: 'examples/mech_statue.sloth',
      });
      lastBuild = res;
      const label = buildHistory.length === 0 ? 'Fredda' : `Calda #${buildHistory.length}`;
      buildHistory = [
        ...buildHistory,
        { label, elapsed_ms: res.elapsed_ms, wasm_compile_count: res.wasm_compile_count },
      ];

      if (modelGroup) {
        modelGroup.clear();
        const loader = new GLTFLoader();
        for (const part of res.parts) {
          const raw = await invoke<ArrayBuffer>('read_glb', { glbPath: part.glb_path });
          const obj = await loadGlbBytes(raw, loader);
          modelGroup.add(obj);
        }
        frameModel(modelGroup);
      }

      const tris = res.parts.reduce((acc, p) => acc + p.triangles, 0);
      status = `${res.parts.length} parte/i · ${tris.toLocaleString('it-IT')} triangoli · ${res.elapsed_ms.toFixed(0)} ms`;
    } catch (e) {
      errorMsg = String(e);
      status = 'Errore di build';
    } finally {
      building = false;
    }
  }

  onMount(async () => {
    const t0 = performance.now();
    if (viewportEl) {
      initViewport(viewportEl);
    }
    startupMs = Math.round(performance.now() - t0);
    await buildExample();
  });

  onDestroy(() => {
    cancelAnimationFrame(rafId);
    resizeObserver?.disconnect();
    controls?.dispose();
    renderer?.dispose();
  });
</script>

<div class="shell">
  <header class="topbar">
    <div class="brand">
      <Box size={18} />
      <strong>Sloth Studio</strong>
      <span class="badge">M0 prototipo</span>
    </div>
    <div class="actions">
      <button class="btn primary" onclick={buildExample} disabled={building}>
        {#if building}
          <RefreshCw size={14} class="spin" />
          Compilazione…
        {:else}
          <Play size={14} />
          Ricompila mech_statue.sloth
        {/if}
      </button>
    </div>
  </header>

  <main class="main">
    <div class="viewport" bind:this={viewportEl}></div>
    <aside class="panel">
      <h2>Worker &amp; prestazioni</h2>
      <div class="stat"><span>Avvio UI</span><strong>{startupMs ?? '—'} ms</strong></div>
      <div class="stat">
        <span>WASM compilazioni</span>
        <strong class={{ ok: lastBuild?.wasm_compile_count === 1 }}>
          {lastBuild?.wasm_compile_count ?? '—'}
        </strong>
      </div>
      <div class="stat">
        <span>WASM caldo</span>
        <strong>
          {#if lastBuild?.wasm_warm}
            <Flame size={13} class="inline-icon" /> Sì
          {:else}
            No
          {/if}
        </strong>
      </div>
      {#if lastBuild}
        <div class="stat"><span>Front-end</span><strong>{lastBuild.front_ms.toFixed(1)} ms</strong></div>
        <div class="stat"><span>Globals</span><strong>{lastBuild.globals_ms.toFixed(1)} ms</strong></div>
        <div class="stat"><span>Parti</span><strong>{lastBuild.parts_ms.toFixed(1)} ms</strong></div>
        <div class="stat"><span>Totale build</span><strong>{lastBuild.elapsed_ms.toFixed(1)} ms</strong></div>
        <div class="stat"><span>Avvisi / Errori</span><strong>{lastBuild.warnings} / {lastBuild.errors}</strong></div>
      {/if}

      {#if buildHistory.length > 0}
        <h3>Cronologia build</h3>
        <ul class="history">
          {#each buildHistory as entry}
            <li>
              <span>{entry.label}</span>
              <span>{entry.elapsed_ms.toFixed(0)} ms (wasm={entry.wasm_compile_count})</span>
            </li>
          {/each}
        </ul>
      {/if}

      {#if errorMsg}
        <p class="error">{errorMsg}</p>
      {/if}
    </aside>
  </main>

  <footer class="statusbar">
    <span>{status}</span>
    <span>examples/mech_statue.sloth</span>
  </footer>
</div>

<style>
  .shell {
    display: grid;
    grid-template-rows: 44px 1fr 26px;
    height: 100%;
    width: 100%;
  }
  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 12px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .badge {
    font-size: 11px;
    padding: 2px 6px;
    border-radius: 6px;
    border: 1px solid var(--border);
    color: var(--muted);
  }
  .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
  }
  .btn.primary {
    background: var(--honey);
    color: var(--honey-text);
    border-color: var(--honey);
    font-weight: 600;
  }
  .btn:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .main {
    display: grid;
    grid-template-columns: 1fr 260px;
    min-height: 0;
  }
  .viewport {
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  .panel {
    padding: 12px;
    background: var(--surface);
    border-left: 1px solid var(--border);
    overflow-y: auto;
  }
  h2 {
    margin: 0 0 10px;
    font-size: 13px;
  }
  h3 {
    margin: 14px 0 6px;
    font-size: 12px;
    color: var(--muted);
  }
  .stat {
    display: flex;
    justify-content: space-between;
    padding: 4px 0;
    border-bottom: 1px solid var(--border);
    font-variant-numeric: tabular-nums;
  }
  .stat span {
    color: var(--muted);
  }
  .ok {
    color: var(--ok);
  }
  .history {
    list-style: none;
    padding: 0;
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  .history li {
    display: flex;
    justify-content: space-between;
    padding: 3px 0;
    font-size: 12px;
  }
  .error {
    margin-top: 12px;
    color: var(--err);
    white-space: pre-wrap;
    font-size: 12px;
  }
  .statusbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 12px;
    font-size: 12px;
    color: var(--muted);
    background: var(--surface);
    border-top: 1px solid var(--border);
    font-variant-numeric: tabular-nums;
  }
  :global(.spin) {
    animation: spin 1s linear infinite;
  }
  :global(.inline-icon) {
    vertical-align: -2px;
  }
  @keyframes spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }
</style>
