<script lang="ts">
  import type { Frame, Rival } from "../lib/types";
  let { f }: { f: Frame | null } = $props();
  const ahead = $derived(f?.relative.filter((r) => r.gapS >= 0) ?? []);
  const behind = $derived(f?.relative.filter((r) => r.gapS < 0) ?? []);
</script>

{#snippet row(r: Rival)}
  <tr class:pit={r.inPits}>
    <td class="dim">{r.place}</td>
    <td class="name" class:up={r.lapDelta > 0} class:down={r.lapDelta < 0}>{r.name}</td>
    <td class="dim">{r.inPits ? "PIT" : r.class.slice(0, 5)}{#if r.lapDelta} {r.lapDelta > 0 ? "+" : ""}{r.lapDelta}L{/if}</td>
    <td class="gap">{r.gapS >= 0 ? "+" : "−"}{Math.abs(r.gapS).toFixed(1)}</td>
  </tr>
{/snippet}

<table>
  <tbody>
    {#each ahead as r (r.id)}{@render row(r)}{/each}
    <tr class="you"><td></td><td class="name">You</td><td></td><td class="gap">0.0</td></tr>
    {#each behind as r (r.id)}{@render row(r)}{/each}
  </tbody>
</table>

<style>
  table { border-collapse: collapse; width: 250px; font-size: 14px; }
  td { padding: 2px 4px; white-space: nowrap; }
  .name { max-width: 130px; overflow: hidden; text-overflow: ellipsis; }
  .gap { text-align: right; width: 48px; }
  .up { color: var(--bad); }
  .down { color: var(--accent); }
  .pit { opacity: 0.45; }
  .you { background: #4da3ff2e; font-weight: 600; }
</style>
