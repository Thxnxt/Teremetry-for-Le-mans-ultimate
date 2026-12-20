<script lang="ts">
  import type { Frame } from "../lib/types";
  let { f }: { f: Frame | null } = $props();
  const NAMES = ["FL", "FR", "RL", "RR"];
  // Generic window. Tune per car and compound later.
  const color = (c: number) => (c < 70 ? "#2b6cb0" : c > 100 ? "#c53030" : "#2f855a");
</script>

<div class="grid">
  {#each NAMES as name, i}
    {@const t = f?.tyres[i]}
    <div class="corner">
      <div class="head">
        <b>{name}</b>
        {#if t?.flat}<span class="flat">FLAT</span>{/if}
        {#if t?.brakeC != null}<small class="dim">brk {t.brakeC.toFixed(0)}°</small>{/if}
      </div>
      {#if t && t.tempsC.length}
        <!-- Three zones run left to right across the car. -->
        <div class="zones">
          {#each t.tempsC as c}<span style="background:{color(c)}">{c.toFixed(0)}</span>{/each}
        </div>
      {/if}
      <small class="dim">
        {t?.pressureKpa != null ? `${t.pressureKpa.toFixed(0)} kPa` : ""}
        {t?.lifePct != null ? ` · ${t.lifePct.toFixed(0)}%` : ""}
      </small>
    </div>
  {/each}
</div>

<style>
  .grid { display: grid; grid-template-columns: 112px 112px; gap: 8px 14px; }
  .head { display: flex; justify-content: space-between; align-items: baseline; font-size: 13px; }
  .zones { display: flex; gap: 2px; margin: 2px 0; }
  .zones span { flex: 1; text-align: center; font-size: 13px; border-radius: 3px; padding: 3px 0; }
  .flat { color: var(--bad); font-size: 11px; font-weight: 700; }
</style>
