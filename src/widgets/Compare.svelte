<script lang="ts">
  import { brakeStarts, snapshot, trace } from "../lib/analysis";
  import { time } from "../lib/race";
  import type { History } from "../lib/history";

  let {history, close}: {history: History; close: () => void} = $props();
  let data = $state.raw<ReturnType<typeof snapshot>>({laps:[],length:0,track:""});
  let primary = $state(0);
  let reference = $state(0);
  let distance = $state(0);
  const selected = $derived([data.laps[primary],data.laps[reference]]);
  const colors = ["#68ceff","#ffc25c"];
  const channels = [
    {name:"Speed km/h",column:3,max:400},
    {name:"Throttle %",column:6,max:1},
    {name:"Brake %",column:7,max:1}
  ];
  function refresh() {
    data = snapshot(history);
    const completed = data.laps.filter(l => l.complete);
    const last = completed.at(-1) ?? data.laps.at(-1);
    const best = completed.filter(l => l !== last).sort((a,b) => a.seconds! - b.seconds!)[0];
    primary = last ? data.laps.indexOf(last) : 0;
    reference = best ? data.laps.indexOf(best) : primary === 0 ? 1 : primary-1;
    distance = Math.round(data.length / 2);
  }
  refresh();
  const near = $derived(selected.map(l => l?.rows.reduce<number[] | null>((best,row) =>
    Math.abs(row[2]-distance) < (best ? Math.abs(best[2]-distance) : 35) ? row : best, null)));
</script>

<section>
  <b>{data.track} · Lap comparison</b>
  <button onclick={refresh}>Refresh</button>
  <button onclick={close}>Back</button>
  {#if data.laps.length < 2}
    <p>Drive across the finish line and collect samples on the next lap, then refresh.</p>
  {:else}
    {#each selected as lap,i}
      <div style:color={colors[i]}>
        <select aria-label={i ? "Reference lap" : "Selected lap"} value={i ? reference : primary}
          onchange={e => { if (i) reference = +e.currentTarget.value; else primary = +e.currentTarget.value; }}>
          {#each data.laps as option,index}
            <option value={index}>L{option.lap} · {time(option.seconds ?? null,true)}{option.complete ? "" : " (partial)"}</option>
          {/each}
        </select>
        Brake ≥20% (m) · {brakeStarts(lap.rows).join(", ") || "—"}
      </div>
    {/each}
    {#if selected[0].complete && selected[1].complete}
      <p>Lap difference {(selected[0].seconds! - selected[1].seconds!).toFixed(3)} s</p>
    {/if}
    <label>Distance {distance} m <input type="range" min="0" max={Math.floor(data.length)} bind:value={distance}/></label>
    {#each channels as channel}
      <div>{channel.name}
        {#each near as row,i}
          <b style:color={colors[i]}>{row ? (row[channel.column]*(channel.max === 1 ? 100 : 1)).toFixed(1) : "—"}</b>
        {/each}
      </div>
      <svg viewBox="0 0 500 56" aria-label={channel.name}>
        {#each selected as lap,i}
          <path fill="none" stroke={colors[i]} d={trace(lap.rows,data.length,channel.column,channel.max)}/>
        {/each}
        <line x1={500*distance/data.length} x2={500*distance/data.length} y2="56" stroke="white"/>
      </svg>
    {/each}
  {/if}
</section>

<style>
  section {position:fixed;inset:50% auto auto 50%;transform:translate(-50%,-50%);z-index:15;background:#111720;padding:18px;width:min(600px,96vw);max-height:94vh;overflow:auto;font-size:14px;border-radius:8px}
  div,p,label {display:block;margin:8px 0}
  select,button,b {margin-right:8px}
  input {width:65%;vertical-align:middle}
  svg {width:100%;background:#202732}
</style>
