<script lang="ts">
  import type { Snippet } from "svelte";
  import { layout, save, type WidgetId } from "./layout.svelte";

  let { id, edit, children }: { id: WidgetId; edit: boolean; children: Snippet } = $props();

  let box = $state() as HTMLDivElement;
  let grab: { dx: number; dy: number } | null = null;
  const place = $derived(layout[id]);

  function down(e: PointerEvent) {
    if (!edit || (e.target as HTMLElement).closest("button")) return;
    grab = { dx: e.clientX - place.x, dy: e.clientY - place.y };
    box.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!grab) return;
    const clamp = (v: number, max: number) => Math.round(Math.min(Math.max(v, 0), Math.max(max, 0)));
    layout[id].x = clamp(e.clientX - grab.dx, window.innerWidth - box.offsetWidth);
    layout[id].y = clamp(e.clientY - grab.dy, window.innerHeight - box.offsetHeight);
  }
  function up() {
    if (!grab) return;
    grab = null;
    save();
  }
</script>

{#if place.visible}
  <div
    bind:this={box}
    class="widget"
    class:edit
    style="left:{place.x}px; top:{place.y}px"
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
    position: absolute; background: var(--bg); border: 1px solid var(--line);
    border-radius: 10px; padding: 10px 12px;
  }
  .edit { cursor: move; outline: 2px dashed var(--accent); outline-offset: 2px; touch-action: none; }
  .close { position: absolute; top: -12px; right: -12px; width: 24px; height: 24px; padding: 0; border-radius: 50%; }
</style>
