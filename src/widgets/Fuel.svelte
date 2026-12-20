<script lang="ts">
  import type { Frame } from "../lib/types";
  let { f }: { f: Frame | null } = $props();
  const fuel = $derived(f?.fuel);
  const num = (v: number | null | undefined, digits: number, unit = "") =>
    v == null ? "-" : `${v.toFixed(digits)}${unit}`;
</script>

<table>
  <thead><tr><th></th><th>Fuel</th>{#if fuel?.energyPct != null}<th>Energy</th>{/if}</tr></thead>
  <tbody>
    <tr><td class="dim">Now</td><td>{num(fuel?.litres, 1, " L")}</td>{#if fuel?.energyPct != null}<td>{num(fuel.energyPct, 0, "%")}</td>{/if}</tr>
    <tr><td class="dim">Per lap</td><td>{num(fuel?.perLap, 2, " L")}</td>{#if fuel?.energyPct != null}<td>{num(fuel.energyPerLapPct, 1, "%")}</td>{/if}</tr>
    <tr class="big"><td class="dim">Laps</td><td>{num(fuel?.lapsLeft, 1)}</td>{#if fuel?.energyPct != null}<td>{num(fuel.energyLapsLeft, 1)}</td>{/if}</tr>
  </tbody>
</table>

<style>
  table { border-collapse: collapse; width: 196px; font-size: 14px; }
  th { font-weight: 400; font-size: 11px; color: var(--dim); text-align: right; }
  td { padding: 2px 0; text-align: right; }
  td:first-child { text-align: left; }
  .big td:not(:first-child) { font-size: 20px; font-weight: 600; }
</style>
