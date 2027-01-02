<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as THREE from 'three';
  import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
  import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
  import {
    DEFAULT_BED,
    isOutOfBounds,
    layerRevealZ,
    viewDirection,
    type BedVolume,
    type CameraView,
    type SectionAxis,
  } from './camera';

  export interface PartGlbPayload {
    name: string;
    bytes: ArrayBuffer;
    size_mm: [number, number, number];
  }

  import { t, type Locale } from '../i18n';

  interface Props {
    dark: boolean;
    reducedMotion: boolean;
    outdated: boolean;
    bed?: BedVolume;
    wireframe?: boolean;
    sectionAxis?: SectionAxis;
    sectionOffset?: number;
    oncontextlost?: () => void;
    hidden?: readonly string[];
    onbounds?: (min: number[], max: number[]) => void;
    locale: Locale;
  }

  let {
    dark,
    reducedMotion,
    outdated,
    bed = DEFAULT_BED,
    wireframe = false,
    sectionAxis = 'none',
    sectionOffset = 0,
    oncontextlost,
    locale,
    hidden = [],
    onbounds,
  }: Props = $props();

  let containerEl: HTMLDivElement | undefined = $state();
  let webglError = $state<string | null>(null);
  let outOfBounds = $state(false);
  let modelBounds = new THREE.Box3();

  let renderer: THREE.WebGLRenderer | null = null;
  let scene: THREE.Scene | null = null;
  let camera: THREE.PerspectiveCamera | null = null;
  let controls: OrbitControls | null = null;
  let modelGroup: THREE.Group | null = null;
  let gridHelper: THREE.GridHelper | null = null;
  let resizeObserver: ResizeObserver | null = null;

  let sectionPlane = new THREE.Plane(new THREE.Vector3(0, 0, -1), 10000);
  let revealPlane = new THREE.Plane(new THREE.Vector3(0, 0, -1), 10000);

  let renderRaf = 0;
  let animRaf = 0;
  let camAnimRaf = 0;
  let needsRender = false;
  let hasLoadedOnce = false;

  /** On-demand render scheduler: zero frames drawn when scene is idle. */
  function scheduleRender(): void {
    if (needsRender) return;
    needsRender = true;
    renderRaf = requestAnimationFrame(() => {
      needsRender = false;
      if (renderer && scene && camera) {
        renderer.render(scene, camera);
      }
    });
  }

  function activeClippingPlanes(): THREE.Plane[] {
    const planes: THREE.Plane[] = [];
    if (sectionAxis !== 'none') {
      planes.push(sectionPlane);
    }
    if (animRaf !== 0) {
      planes.push(revealPlane);
    }
    return planes;
  }

  function updateSectionPlane(): void {
    if (sectionAxis === 'x') {
      sectionPlane.set(new THREE.Vector3(-1, 0, 0), sectionOffset);
    } else if (sectionAxis === 'y') {
      sectionPlane.set(new THREE.Vector3(0, -1, 0), sectionOffset);
    } else if (sectionAxis === 'z') {
      sectionPlane.set(new THREE.Vector3(0, 0, -1), sectionOffset);
    }
    applyMaterialState();
    scheduleRender();
  }

  function applyMaterialState(): void {
    if (!modelGroup) return;
    const planes = activeClippingPlanes();
    modelGroup.traverse((obj) => {
      if (!(obj instanceof THREE.Mesh)) return;
      const mats = Array.isArray(obj.material) ? obj.material : [obj.material];
      for (const mat of mats) {
        if (mat instanceof THREE.MeshStandardMaterial) {
          mat.wireframe = wireframe;
          mat.clippingPlanes = planes;
          mat.clipShadows = true;
          mat.transparent = outdated;
          mat.opacity = outdated ? 0.55 : 1.0;
          mat.needsUpdate = true;
        }
      }
    });
  }

  /** Signature animation: piece grows layer-by-layer along +Z over 700 ms. */
  export function playLayerReveal(durationMs = 700): void {
    cancelAnimationFrame(animRaf);
    animRaf = 0;
    if (reducedMotion || modelBounds.isEmpty()) {
      applyMaterialState();
      scheduleRender();
      return;
    }
    const minZ = modelBounds.min.z;
    const maxZ = modelBounds.max.z + 0.5;
    const t0 = performance.now();

    const step = (now: number) => {
      const progress = Math.min(1, (now - t0) / durationMs);
      const z = layerRevealZ(minZ, maxZ, progress);
      revealPlane.set(new THREE.Vector3(0, 0, -1), z);
      applyMaterialState();
      if (renderer && scene && camera) {
        renderer.render(scene, camera);
      }
      if (progress < 1) {
        animRaf = requestAnimationFrame(step);
      } else {
        animRaf = 0;
        applyMaterialState();
        scheduleRender();
      }
    };
    animRaf = requestAnimationFrame(step);
  }

  /** Moves camera smoothly to a preset view (350 ms; instant when reducedMotion is active). */
  export function setView(view: CameraView): void {
    if (!camera || !controls) return;
    cancelAnimationFrame(camAnimRaf);
    const center = new THREE.Vector3();
    const size = new THREE.Vector3();
    if (modelBounds.isEmpty()) {
      center.set(0, 0, 20);
      size.set(80, 80, 80);
    } else {
      modelBounds.getCenter(center);
      modelBounds.getSize(size);
    }
    // Fit the bounding sphere in the narrower of the two fields of view (panes are resizable).
    const vHalf = THREE.MathUtils.degToRad(camera.fov / 2);
    const hHalf = Math.atan(Math.tan(vHalf) * camera.aspect);
    const dist = (Math.max(size.length() / 2, 8) / Math.sin(Math.min(vHalf, hHalf))) * 1.1;
    const dir = new THREE.Vector3(...viewDirection(view)).normalize();
    const endPos = center.clone().addScaledVector(dir, dist);
    const startPos = camera.position.clone();
    const startTarget = controls.target.clone();

    if (reducedMotion) {
      camera.position.copy(endPos);
      controls.target.copy(center);
      camera.updateProjectionMatrix();
      controls.update();
      scheduleRender();
      return;
    }

    const t0 = performance.now();
    const duration = 350;
    const step = (now: number) => {
      if (!camera || !controls) return;
      const p = Math.min(1, (now - t0) / duration);
      const eased = 1 - (1 - p) ** 3;
      camera.position.lerpVectors(startPos, endPos, eased);
      controls.target.lerpVectors(startTarget, center, eased);
      controls.update();
      if (renderer && scene) renderer.render(scene, camera);
      if (p < 1) {
        camAnimRaf = requestAnimationFrame(step);
      } else {
        camAnimRaf = 0;
      }
    };
    camAnimRaf = requestAnimationFrame(step);
  }

  export async function loadParts(parts: readonly PartGlbPayload[]): Promise<void> {
    if (!modelGroup) return;
    const loader = new GLTFLoader();
    const nextGroup = new THREE.Group();
    let anyOverflow = false;

    for (const part of parts) {
      if (isOutOfBounds(part.size_mm, bed)) anyOverflow = true;
      const sceneObj = await new Promise<THREE.Group>((resolve, reject) => {
        loader.parse(part.bytes, '', (gltf) => resolve(gltf.scene), reject);
      });
      // The engine writes standard glTF (metres, Y-up); the viewport is millimetres, Z-up.
      sceneObj.scale.setScalar(1000);
      sceneObj.rotation.x = Math.PI / 2;
      sceneObj.name = part.name;
      sceneObj.visible = !hidden.includes(part.name);
      nextGroup.add(sceneObj);
    }

    modelGroup.clear();
    while (nextGroup.children.length > 0) {
      modelGroup.add(nextGroup.children[0]);
    }
    partSizes = parts.map((p) => p.size_mm);
    modelGroup.updateMatrixWorld(true);
    modelBounds.setFromObject(modelGroup);
    outOfBounds = anyOverflow;
    onbounds?.(modelBounds.min.toArray(), modelBounds.max.toArray());
    applyMaterialState();

    if (!hasLoadedOnce) {
      hasLoadedOnce = true;
      setView('iso');
      playLayerReveal(700);
    } else {
      scheduleRender();
    }
  }

  function rebuildGrid(): void {
    if (!scene) return;
    if (gridHelper) {
      scene.remove(gridHelper);
      gridHelper.geometry.dispose();
    }
    const size = Math.max(bed.x, bed.y);
    gridHelper = new THREE.GridHelper(
      size,
      Math.max(4, Math.round(size / 10)),
      dark ? 0x2c3a4a : 0xaab4c0,
      dark ? 0x141a22 : 0xd5dbe3,
    );
    gridHelper.rotation.x = Math.PI / 2;
    scene.add(gridHelper);
  }

  onMount(() => {
    if (!containerEl) return;
    const w = Math.max(containerEl.clientWidth, 1);
    const h = Math.max(containerEl.clientHeight, 1);

    try {
      renderer = new THREE.WebGLRenderer({ antialias: true });
    } catch {
      webglError = 'WebGL is not available on this device.';
      return;
    }

    renderer.localClippingEnabled = true;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(w, h);
    containerEl.appendChild(renderer.domElement);

    renderer.domElement.addEventListener('webglcontextlost', (e) => {
      e.preventDefault();
      oncontextlost?.();
    });
    renderer.domElement.addEventListener('webglcontextrestored', scheduleRender);

    scene = new THREE.Scene();
    scene.background = new THREE.Color(dark ? 0x000000 : 0xf4f6f8);

    camera = new THREE.PerspectiveCamera(40, w / h, 0.1, 5000);
    camera.up.set(0, 0, 1);
    camera.position.set(160, -180, 130);

    controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = false;
    controls.target.set(0, 0, 20);
    controls.update();
    controls.addEventListener('change', scheduleRender);

    const hemi = new THREE.HemisphereLight(0xffffff, dark ? 0x1a2230 : 0xc5ccd6, 1.1);
    hemi.position.set(0, 0, 300);
    scene.add(hemi);

    const key = new THREE.DirectionalLight(0xffffff, 1.4);
    key.position.set(150, -120, 220);
    scene.add(key);

    const rim = new THREE.DirectionalLight(0xdbe8ff, 0.45);
    rim.position.set(-140, 160, 120);
    scene.add(rim);

    rebuildGrid();

    modelGroup = new THREE.Group();
    scene.add(modelGroup);

    resizeObserver = new ResizeObserver(() => {
      if (!containerEl || !renderer || !camera) return;
      const cw = Math.max(containerEl.clientWidth, 1);
      const ch = Math.max(containerEl.clientHeight, 1);
      camera.aspect = cw / ch;
      camera.updateProjectionMatrix();
      renderer.setSize(cw, ch);
      scheduleRender();
    });
    resizeObserver.observe(containerEl);
    scheduleRender();
  });

  $effect(() => {
    void dark;
    if (scene) {
      scene.background = new THREE.Color(dark ? 0x000000 : 0xf4f6f8);
      rebuildGrid();
      scheduleRender();
    }
  });

  let partSizes: PartGlbPayload['size_mm'][] = [];

  $effect(() => {
    const volume = bed;
    outOfBounds = partSizes.some((s) => isOutOfBounds(s, volume));
    rebuildGrid();
    scheduleRender();
  });

  $effect(() => {
    const names = hidden;
    modelGroup?.children.forEach((c) => (c.visible = !names.includes(c.name)));
    scheduleRender();
  });

  $effect(() => {
    void wireframe;
    void outdated;
    applyMaterialState();
    scheduleRender();
  });

  $effect(() => {
    void sectionAxis;
    void sectionOffset;
    updateSectionPlane();
  });

  onDestroy(() => {
    cancelAnimationFrame(renderRaf);
    cancelAnimationFrame(animRaf);
    cancelAnimationFrame(camAnimRaf);
    resizeObserver?.disconnect();
    controls?.dispose();
    renderer?.dispose();
  });
</script>

<div class={{ 'vp-wrap': true, outdated }}>
  {#if webglError}
    <div class="vp-fallback">{t(locale, 'vp.noWebgl')}</div>
  {:else}
    <div class="vp-canvas" bind:this={containerEl}></div>
  {/if}
  {#if outdated}
    <div class="vp-badge warn">{t(locale, 'vp.outdated')}</div>
  {:else if outOfBounds}
    <div class="vp-badge warn">{t(locale, 'vp.outOfBounds')} ({bed.x}×{bed.y}×{bed.z} mm)</div>
  {/if}
</div>

<style>
  .vp-wrap {
    position: relative;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
  }
  .vp-canvas {
    width: 100%;
    height: 100%;
  }
  .vp-wrap.outdated .vp-canvas {
    filter: saturate(0.25);
  }
  .vp-fallback {
    display: grid;
    place-items: center;
    height: 100%;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .vp-badge {
    position: absolute;
    top: var(--space-3);
    left: var(--space-3);
    padding: 4px 10px;
    border-radius: var(--radius-control);
    font-size: var(--text-xs);
    font-weight: 600;
    border: 1px solid var(--border);
    background: var(--surface);
  }
  .vp-badge.warn {
    color: var(--warning);
    background: var(--warning-bg);
    border-color: var(--warning);
  }
</style>
