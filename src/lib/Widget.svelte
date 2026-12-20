<script lang="ts">
  import type { Snippet } from "svelte";
  import { layout, save, settings, type WidgetId } from "./layout.svelte";

  let { id, edit, children }: { id: WidgetId; edit: boolean; children: Snippet } = $props();

  let box = $state() as HTMLDivElement;
  let grab: { dx: number; dy: number } | null = null;
  let width = $state(0);
  let height = $state(0);
  let viewport = $state({w: window.innerWidth, h: window.innerHeight});
  const place = $derived(layout[id]);
  const scale = $derived(place.scale ?? settings.scale);
  const left = $derived(Math.max(0, Math.min(place.x, viewport.w - width * scale)));
  const top = $derived(Math.max(0, Math.min(place.y, viewport.h - height * scale)));

  function down(e: PointerEvent) {
    if (!edit || (e.target as HTMLElement).closest("button")) return;
    grab = { dx: e.clientX - left, dy: e.clientY - top };
    box.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!grab) return;
    const clamp = (v: number, max: number) => Math.round(Math.min(Math.max(v, 0), Math.max(max, 0)));
    layout[id].x = clamp(e.clientX - grab.dx, window.innerWidth - width * scale);
    layout[id].y = clamp(e.clientY - grab.dy, window.innerHeight - height * scale);
  }
  function up() {
    if (!grab) return;
    grab = null;
    save();
  }
</script>

<svelte:window onresize={() => viewport = {w: window.innerWidth, h: window.innerHeight}} />
{#if place.visible}
  <div
    bind:this={box}
    bind:offsetWidth={width}
    bind:offsetHeight={height}
    class="widget"
    data-widget={id}
    class:edit
    data-theme={place.theme}
    style="left:{left}px; top:{top}px; transform-origin:top left; transform:scale({scale}); background:rgba(var(--surface,12,15,20),{(place.opacity ?? settings.opacity)/100})"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    role="group"
  >
    {@render children()}
    {#if edit}
      <button class="close" title="Hide" onclick={() => { layout[id].visible = false; save(); }}>×</button>
    {/if}
  </div>
{/if}

<style>
  .widget {
    backdrop-filter:blur(9px);
    position: absolute; background: var(--bg); border: 1px solid var(--line);
    border-radius: 10px; padding: 10px 12px;
  }
  .edit { cursor: move; outline: 2px dashed var(--accent); outline-offset: 2px; touch-action: none; }
  .close { position: absolute; top: -12px; right: -12px; width: 24px; height: 24px; padding: 0; border-radius: 50%; }
</style>
