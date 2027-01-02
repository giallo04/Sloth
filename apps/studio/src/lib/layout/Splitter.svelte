<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 Gianluca Cinquegrana -->
<script lang="ts">
  interface Props {
    axis: 'x' | 'y';
    value: number;
    /** 1 when dragging right/down grows the pane, -1 otherwise. */
    direction?: 1 | -1;
    label: string;
    onresize: (next: number) => void;
    onreset: () => void;
  }

  let { axis, value, direction = 1, label, onresize, onreset }: Props = $props();
  let start: { pos: number; size: number } | null = $state(null);

  const point = (e: PointerEvent) => (axis === 'x' ? e.clientX : e.clientY);

  function down(e: PointerEvent): void {
    if (e.button !== 0) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    start = { pos: point(e), size: value };
  }

  function move(e: PointerEvent): void {
    if (start) onresize(start.size + (point(e) - start.pos) * direction);
  }

  function key(e: KeyboardEvent): void {
    const less = axis === 'x' ? 'ArrowLeft' : 'ArrowUp';
    const more = axis === 'x' ? 'ArrowRight' : 'ArrowDown';
    if (e.key !== less && e.key !== more) return;
    e.preventDefault();
    onresize(value + (e.key === more ? 16 : -16) * direction);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={['splitter', axis, { active: start !== null }]}
  role="separator"
  tabindex="0"
  aria-orientation={axis === 'x' ? 'vertical' : 'horizontal'}
  aria-label={label}
  aria-valuenow={value}
  data-tip={label}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={() => (start = null)}
  onlostpointercapture={() => (start = null)}
  ondblclick={onreset}
  onkeydown={key}
></div>

<style>
  .splitter { flex: 0 0 5px; background: var(--border); background-clip: content-box; touch-action: none; z-index: 2; }
  .splitter.x { cursor: col-resize; padding: 0 2px; }
  .splitter.y { cursor: row-resize; padding: 2px 0; height: 5px; }
  .splitter:hover, .splitter.active, .splitter:focus-visible { background: var(--accent-strong); outline: none; }
</style>
