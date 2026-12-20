<script lang="ts">
  import type { Frame } from "../lib/types";
  let { f }: { f: Frame | null } = $props();

  const LIGHTS = 14;
  const ratio = $derived(f && f.maxRpm > 0 ? f.rpm / f.maxRpm : 0);
  // The bar covers the top 30% of the rev range.
  const lit = $derived(Math.round(Math.max(0, Math.min(1, (ratio - 0.7) / 0.28)) * LIGHTS));
  const gear = $derived(!f ? "-" : f.gear < 0 ? "R" : f.gear === 0 ? "N" : String(f.gear));
</script>

<div class="lights" class:shift={ratio >= 0.97}>
  {#each Array(LIGHTS) as _, i}
    <i class:on={i < lit} style="--c:{i < 8 ? 'var(--good)' : i < 11 ? 'var(--warn)' : 'var(--bad)'}"></i>
  {/each}
</div>
<div class="row">
  <div class="side"><b>{f ? f.rpm.toFixed(0) : "-"}</b><small class="dim">rpm</small></div>
  <div class="gear">{gear}</div>
  <div class="side"><b>{f ? f.speedKmh.toFixed(0) : "-"}</b><small class="dim">{f?.limiter ? "PIT LIMIT" : "km/h"}</small></div>
</div>

<style>
  .lights { display: flex; gap: 4px; width: 256px; }
  i { flex: 1; height: 10px; border-radius: 2px; background: #ffffff14; }
  i.on { background: var(--c); }
  .shift i.on { background: var(--accent); }
  .row { display: flex; align-items: center; justify-content: space-between; }
  .gear { font-size: 64px; font-weight: 700; line-height: 1.1; }
  .side { display: flex; flex-direction: column; align-items: center; width: 90px; }
  b { font-size: 24px; }
</style>
