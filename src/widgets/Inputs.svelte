<script lang="ts">
  import type { Frame } from "../lib/types";
  let { f }: { f: Frame | null } = $props();
  const pct = (v: number | undefined) => `${Math.round((v ?? 0) * 100)}%`;
</script>

<div class="bars">
  {#each [
    { label: f?.absActive ? "ABS" : "BRK", value: f?.brake, color: f?.absActive ? "var(--warn)" : "var(--bad)" },
    { label: f?.tcActive ? "TC" : "THR", value: f?.throttle, color: f?.tcActive ? "var(--warn)" : "var(--good)" },
  ] as bar}
    <div class="col">
      <div class="track"><div style="height:{pct(bar.value)}; background:{bar.color}"></div></div>
      <small class="dim">{bar.label}</small>
    </div>
  {/each}
</div>
<div class="steer">
  <div class="fill" style="left:{50 + Math.min(f?.steering ?? 0, 0) * 50}%; width:{Math.abs(f?.steering ?? 0) * 50}%"></div>
  <div class="mid"></div>
</div>
<div class="deg dim">{Math.abs(f?.steeringDeg ?? 0).toFixed(0)}° {(f?.steeringDeg ?? 0) < 0 ? "L" : "R"}</div>

<style>
  .bars { display: flex; gap: 14px; justify-content: center; }
  .col { display: flex; flex-direction: column; align-items: center; gap: 2px; width: 34px; }
  .track { width: 22px; height: 90px; background: #ffffff14; border-radius: 4px; display: flex; align-items: flex-end; overflow: hidden; }
  .track div { width: 100%; }
  .steer { position: relative; width: 170px; height: 10px; background: #ffffff14; border-radius: 4px; margin-top: 8px; }
  .fill { position: absolute; top: 0; bottom: 0; background: var(--accent); }
  .mid { position: absolute; left: 50%; top: -3px; bottom: -3px; width: 2px; background: var(--text); }
  .deg { text-align: center; font-size: 11px; margin-top: 4px; }
</style>
