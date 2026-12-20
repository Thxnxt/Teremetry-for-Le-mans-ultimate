<script lang="ts">
  import {invoke} from "@tauri-apps/api/core";
  import {debug as d,latest,previous,clear,toggle,copy,save} from "../lib/recorder.svelte";
  import {parsePresentMon} from "../lib/presentmon";
  import {fmt} from "../lib/report";
  import {settings} from "../lib/layout.svelte";
  let {web}:{web:boolean}=$props();
  let file:HTMLInputElement;
  const busy=$derived(!!d.phase||d.saving);
  const run=$derived(latest());
  const prev=$derived(previous());
  async function loadCsv(){
    const csv=file.files?.[0];
    if(!csv)return;
    file.value="";
    d.csv=null;
    try{
      if(csv.size>64*1024*1024)throw Error("CSV over 64 MiB. Trim to the measured session.");
      d.csv=parsePresentMon(await csv.text());
      d.message=d.csv.warning;
    }catch(e){d.message=String(e)}
  }
</script>

<section class="recorder">
  <div class="top">
    <h3>Performance Debug Recorder</h3>
    <b class:live={!!d.phase}>{d.phase?d.phase+" · "+d.progress+"s":"Idle"} · {settings.refresh} Hz</b>
  </div>
  <p>{web?"Recording requires the Windows desktop app.":d.hotkey?"Ctrl + Shift + D to start or stop. Use Show HUD before the countdown ends.":"Shortcut in use. Use the record button."}</p>
  <fieldset disabled={busy}>
    <div class="fields">
      <label>Scenario label<input list="scenarios" maxlength="44" bind:value={d.scenario.label}/></label>
      <datalist id="scenarios">{#each ["Baseline 30Hz","Test 60Hz","Demo Mode","LMU Live"] as v}<option value={v}></option>{/each}</datalist>
      <label>Countdown<select bind:value={d.delay}><option value={5}>5 seconds</option><option value={0}>Off</option></select></label>
      <label>Duration<select bind:value={d.seconds}>{#each [30,60,180,0] as s}<option value={s}>{s?s+" seconds":"Manual Stop"}</option>{/each}</select></label>
    </div>
    <div class="fields four">
      <label>Track<input placeholder="Monza" bind:value={d.scenario.track}/></label>
      <label>Car<input placeholder="LMGT3" bind:value={d.scenario.car}/></label>
      <label>AI cars<input type="number" min="0" bind:value={d.scenario.ai}/></label>
      <label>Weather<input placeholder="Dry" bind:value={d.scenario.weather}/></label>
    </div>
    <label>Notes<input placeholder="Session conditions or stutters noticed" bind:value={d.scenario.notes}/></label>
  </fieldset>
  <div class="actions">
    <button class="primary" disabled={web||d.saving} onclick={toggle}>{d.phase?"Stop Recording":"Start Recording"}</button>
    <button disabled={!run||busy} onclick={save}>Export Report</button>
    <button disabled={!run||busy} onclick={copy}>Copy Markdown Summary</button>
    <button disabled={web} onclick={()=>invoke("open_reports").catch(e=>d.message=String(e))}>Open Reports Folder</button>
  </div>
  <p role="status">{d.message||"Auto-save · JSON + Markdown in LocalAppData / Teremety / debug-reports"}</p>
  {#if run}
    <table>
      <thead><tr><th>HUD run</th><th>Hz</th><th>P99 ms</th><th>Max ms</th><th>≥33 ms</th></tr></thead>
      <tbody>
        {#each [run,prev.run] as r,i}
          {#if r}<tr><td>{i?prev.label:"Latest"} · {r.initial.refresh} Hz</td><td>{fmt(r.summary.averageHz)}</td><td>{fmt(r.summary.p99Ms)}</td><td>{fmt(r.summary.maxMs)}</td><td>{r.summary.spikes33}</td></tr>{/if}
        {/each}
      </tbody>
    </table>
    <button disabled={busy} onclick={clear}>Clear comparison</button>
  {/if}
  <details>
    <summary>Game metrics · optional</summary>
    <fieldset disabled={busy}>
      <p>After recording, import one LMU stream and export again. External data clears when the next run begins.</p>
      <input hidden type="file" accept=".csv" bind:this={file} onchange={loadCsv}/>
      <button onclick={()=>file.click()}>Import PresentMon CSV</button>
      {#if d.csv}<span>{fmt(d.csv.averageFps)} FPS · 1% low {fmt(d.csv.low1)} · {d.csv.frames} frames</span>{/if}
      <div class="fields">
        <label>Manual FPS<input type="number" min="0" step="any" bind:value={d.manual.averageFps}/></label>
        <label>1% Low<input type="number" min="0" step="any" bind:value={d.manual.low1}/></label>
        <label>GPU %<input type="number" min="0" max="100" step="any" bind:value={d.manual.gpuPct}/></label>
      </div>
      <button onclick={()=>{d.csv=null;d.manual={}}}>Clear external data</button>
    </fieldset>
  </details>
</section>
<style>
  .recorder{background:#131822;border:var(--border);border-radius:10px;padding:18px;margin:0 0 16px;max-width:960px}
  .top,.actions{display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap}
  .actions{justify-content:flex-start;margin-top:12px}
  .top b{color:var(--cyan);font-size:13px}.top b.live{color:#ffb240}
  fieldset{border:0;min-width:0;margin-top:10px}
  .fields{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px}
  .four{grid-template-columns:repeat(4,minmax(0,1fr))}
  .recorder label{display:grid;grid-template-columns:1fr;gap:6px;color:#b4c3d8;min-width:0;font-size:13px}
  .recorder input,.recorder select{width:100%;max-width:none;min-width:0;padding:8px}
  p,td,th,summary{font-size:13px;line-height:1.5}
  p{color:#9bafca;margin:9px 0;overflow-wrap:anywhere}
  button:disabled{opacity:.5;cursor:default}
  summary{cursor:pointer;color:var(--cyan);margin-top:12px}
  table{width:100%;margin:12px 0;text-align:right}td,th{padding:6px;border-bottom:var(--border)}
  td:first-child,th:first-child{text-align:left}
  @media(max-width:1050px){.fields{grid-template-columns:repeat(2,minmax(0,1fr))}}
</style>
