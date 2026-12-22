<script lang="ts">
 import {onMount} from "svelte";
 import {feed} from "../lib/inputs.svelte";
 import {tape,player,start,stop,desktop,action,open,seek,refresh} from "../lib/replay.svelte";
 import {catalog} from "../lib/catalog";
 import {stamp} from "../lib/laps";
 import type {Race} from "../lib/types";
 import Panel from "./Panel.svelte";
 let {race,mock,compare}:{race:Race|null;mock:boolean;compare:()=>void}=$props();
 let picker=$state<HTMLInputElement>();
 let confirm=$state("");
 const duration=$derived(player.index.at(-1)?.t??0);
 const events=$derived(player.index.filter(k=>k.events.length));
 const current=$derived(player.row);
 const key=$derived(current?.index);
 const review=$derived(events.filter(e=>e.actual&&(e.events.includes("Pit Out")||e.events.includes("Undercut settled"))));
 const fields=[["box","Box lap"],["fill","Net fuel · L"],["loss","Pit loss · s"],["position","Rejoin"],["under","Undercut · s"]] as const;
 const num=(n?:number|null)=>n!=null&&Number.isFinite(n)?n.toFixed(2):"N/A";
 function jump(t:number){tape.playing=false;void seek(t)}
 function play(){if(tape.pos>=duration)void seek(0);tape.playing=!tape.playing}
 onMount(()=>{
   void refresh().catch(e=>tape.message=String(e));
   return ()=>{tape.playing=false}
 });
 $effect(()=>{
   if(!tape.playing)return;
   let last=performance.now(),frame=0;
   function update(now:number){
     if(!tape.loading){
       const t=tape.pos+(now-last)*tape.speed;
       void seek(t);
       if(t>=duration)tape.playing=false;
     }
     last=now;frame=requestAnimationFrame(update);
   }
   frame=requestAnimationFrame(update);
   return ()=>cancelAnimationFrame(frame);
 });
</script>
<div class="replay">
{#if tape.message}<p role="status">{tape.message}</p>{/if}
{#if !tape.active}
  <section>
    <h3>Session recording</h3>
    <div class="actions">
      <button class="primary" disabled={!desktop||tape.busy} onclick={()=>tape.recording?stop():start(race,mock,feed.epoch)}>{tape.recording?"Stop Recording":"Start Recording"}</button>
      <b>{tape.recording?stamp(tape.elapsed/1000):mock?"Demo Mode":race?.track??"Waiting for LMU"}</b>
      <label><input type="checkbox" disabled={!desktop} bind:checked={tape.auto} onchange={e=>localStorage.setItem("sessionAuto",e.currentTarget.checked?"yes":"no")}/>Auto-record when LMU is Live</label>
    </div>
    <p>Ctrl+Shift+T · Open launcher / Ctrl+Shift+R · Start or stop session<br/>Local sessions · 250 MB limit · stops below 512 MiB free</p>
  </section>
  <section>
    <div class="actions">
      <h3>Session library</h3>
      <button class="chosen" disabled={tape.busy||tape.recording} onclick={()=>action("fixture")}>Play Monza demo</button>
      <button disabled={!desktop||tape.busy||tape.recording} onclick={()=>picker?.click()}>Import</button>
      <input hidden type="file" accept=".trm" bind:this={picker} onchange={e=>{const f=e.currentTarget.files?.[0];if(f)void action("import","",f);e.currentTarget.value=""}}/>
    </div>
    {#if !desktop}<p>Desktop required for recording and file access.</p>{/if}
    {#each player.library as item}
      <div class="library">
       <div><b>{item.meta.track} · {item.meta.car} / {item.meta.class}</b>
         <p>{item.meta.source} · {item.meta.created?.slice(0,19)} UTC · {item.meta.hz} Hz · {item.meta.rule} · {stamp(item.duration/1000)} · {(item.bytes/1e6).toFixed(2)} MB {item.recovered?"· Recovered":""}</p></div>
       <button disabled={tape.busy||tape.recording||!item.count} onclick={()=>open(item.id)}>Open</button>
       <button disabled={tape.busy||tape.recording} onclick={()=>action("export",item.id)}>Export</button>
       <button disabled={tape.busy||tape.recording} onclick={()=>{if(confirm===item.id)void action("delete",item.id);confirm=confirm===item.id?"":item.id}}>{confirm===item.id?"Confirm delete":"Delete"}</button>
      </div>
    {:else}<p>Start a recording or open the four-lap Monza demo.</p>{/each}
  </section>
{:else}
  <section>
    <div class="actions">
      <button class="primary" onclick={play}>{tape.playing?"Pause":"Play"}</button>
      <button onclick={()=>jump(tape.pos-1000/(player.library.find(x=>x.id===tape.id)?.meta.hz||30))}>− Step</button>
      <button onclick={()=>jump(tape.pos+1000/(player.library.find(x=>x.id===tape.id)?.meta.hz||30))}>+ Step</button>
      <select aria-label="Playback speed" bind:value={tape.speed}>{#each [.25,.5,1,2,4] as rate}<option value={rate}>{rate}×</option>{/each}</select>
      <b>{stamp(tape.pos/1000)} / {stamp(duration/1000)}</b>
      <button disabled={player.laps.length<2} onclick={compare}>Compare laps ({player.laps.length})</button>
      {#if desktop}<button onclick={()=>action("export",tape.id)}>Export</button>{/if}
    </div>
    <div class="timeline">
      {#each events as e}
        <button title={e.events.join(" · ")} aria-label={"Seek "+e.events.join(" ")} style:left={100*e.t/(duration||1)+"%"} onclick={()=>jump(e.t)}></button>
      {/each}
      <input aria-label="Timeline" type="range" min="0" max={duration} step="1" value={tape.pos} oninput={e=>jump(e.currentTarget.valueAsNumber)}/>
    </div>
    <div class="markers">
      {#each events as e}
        <button class:chosen={key?.t===e.t} onclick={()=>jump(e.t)}>{stamp(e.t/1000)} · {e.events.join(" / ")}</button>
      {/each}
    </div>
    <p>{current?.race?.track??"No scoring"} · L{key?.lap} · {key?.flag} · {key?.state} · {key?.events.join(" / ")}</p>
    {#if current?.race?.rawFlags}
      {@const raw=current.race.rawFlags}
      <p>Phase {raw.gamePhase} · Yellow state {raw.yellowFlagState} · Sectors {Array.isArray(raw.sectorFlag)?raw.sectorFlag.join(" / "):"N/A"} · Under yellow {raw.underYellow} · Car flag {raw.vehicleFlag} · Count {raw.countLapFlag} · Invalid {raw.lapInvalidated??"N/A"}</p>
    {:else if current?.race && key?.state==="live"}
      <p>Legacy recording · raw flags unavailable. Recorded yellow flags are unverified.</p>
    {/if}
  </section>
  {#if current?.frame && current.race}
    <div class="panels">
      {#each catalog as item}
        <section data-replay={item.id}><h4>{item.title}</h4>
          <div style:zoom={item.id==="inputs"?.55:item.id==="standings"?.68:1}>
          <Panel id={item.id} f={current.frame} race={current.race} sample={key?.state==="Demo"}/>
          </div>
        </section>
      {/each}
    </div>
  {:else}<p>Waiting for a recorded frame</p>{/if}
  {#each review as e}
    <section><h3>Pit review · {stamp(e.t/1000)}</h3>
      <table><thead><tr><th>Metric</th><th>Predicted</th><th>Observed / estimated</th><th>Difference</th></tr></thead>
        <tbody>{#each fields as [k,label]}<tr><td>{label}</td><td>{num(e.prediction?.[k])}</td><td>{num(e.actual?.[k])}</td><td>{num(e.diff?.[k])}</td></tr>{/each}</tbody>
      </table>
    </section>
  {/each}
{/if}
</div>
<style>
 section{background:#131822;border:var(--border);border-radius:10px;padding:16px;margin:0 0 14px;overflow:auto}
 .actions,.library,.markers{display:flex;align-items:center;gap:9px;flex-wrap:wrap}
 .actions{margin:8px 0}.actions h3,.library>div{margin-right:auto}
 p{color:#aebed1;font-size:13px;margin:8px 0;overflow-wrap:anywhere}
 b,h4{color:var(--cyan)}h4{margin-bottom:12px}
 .library{padding-top:14px;border-top:var(--border);margin-top:12px}
 .timeline{position:relative;padding-top:20px;margin:16px 8px 8px}
 .timeline button{position:absolute;top:0;padding:0;width:6px;height:18px;background:#ffbd56;transform:translateX(-50%)}
 .timeline input{width:100%;max-width:none;padding:0;margin:0}
 .markers{max-height:86px;overflow:auto}
 .markers button{font-size:11px;padding:5px 8px}
 .panels{display:grid;gap:12px;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));margin-bottom:14px}
 .panels section{margin:0}
 table{width:100%;margin-top:10px;text-align:right}th,td{padding:6px}td:first-child,th:first-child{text-align:left}
</style>