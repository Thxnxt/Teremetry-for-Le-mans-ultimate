<script lang="ts">
  import type { Frame } from "../lib/types";
  let { f }: { f: Frame | null } = $props();
  const d = $derived(f?.delta ?? null);
  const width = $derived(d === null ? 0 : (Math.min(Math.abs(d), 2) / 2) * 50);
  const color = $derived((d ?? 0) <= 0 ? "var(--good)" : "var(--bad)");
</script>

<div class="bar">
  <!-- Faster grows left, slower grows right. -->
  <div class="fill" style="background:{color}; width:{width}%; left:{(d ?? 0) <= 0 ? 50 - width : 50}%"></div>
  <div class="mid"></div>
</div>
<div class="num" style="color:{d === null ? 'var(--dim)' : color}">
  {d === null ? "no best lap" : `${d > 0 ? "+" : ""}${d.toFixed(3)}`}
</div>

<style>
  .bar { position: relative; width: 236px; height: 12px; background: #ffffff14; border-radius: 4px; overflow: hidden; }
  .fill { position: absolute; top: 0; bottom: 0; }
  .mid { position: absolute; left: 50%; top: 0; bottom: 0; width: 2px; background: var(--text); }
  .num { text-align: center; font-size: 22px; font-weight: 600; margin-top: 4px; }
</style>
