<script lang="ts">
  import { Activity, Blocks, LayoutDashboard, Settings2, SlidersHorizontal, Move, Eye, Play, Monitor, X, Radio } from "@lucide/svelte";
  import type {Snippet} from "svelte";
  import type {Message,Race,UiState} from "./lib/types";
  import {catalog,type PanelId} from "./lib/catalog";
  import {layout,settings,save,reset,profiles,selectProfile,WIDGETS} from "./lib/layout.svelte";
  import Strategy from "./widgets/Strategy.svelte";
  import {desk,pit,savePit,trackKey} from "./lib/pit.svelte";
  import Tyres from "./widgets/Tyres.svelte";
  import Replay from "./widgets/Replay.svelte";
  import {tape,closeReplay} from "./lib/replay.svelte";
  import Analysis from "./widgets/Analysis.svelte";
  import Recorder from "./widgets/Recorder.svelte";
  import Panel from "./widgets/Panel.svelte";
  import {demo} from "./lib/demo";
  let {msg,race,ui,version,edit,toggle,show,updates,tools,web}:{
    msg:Message;race:Race|null;ui:UiState;version:string;edit:()=>void;toggle:()=>void;
    show:()=>void;updates:Snippet;tools:Snippet;web:boolean
  }=$props();
  const nav=[["Overlays",Blocks],["Analysis",Activity],["Strategy",SlidersHorizontal],["Tyres",Activity],["Replay",Play],["Layouts",LayoutDashboard],["Settings",Settings2],["Diagnostics",Activity]] as const;
  let page=$state(sessionStorage.getItem("lastDiagnostic")==="yes"?"Diagnostics":"Overlays");
  $effect(()=>sessionStorage.setItem("lastDiagnostic",page==="Diagnostics"?"yes":"no"));
  $effect(()=>{desk.page=page});
  let expanded=$state<PanelId|null>(null);
  let preview=$state<PanelId|null>(null);
  const sample=demo(1.8);
  const f=$derived(msg.frame??sample.frame);
  const grid=$derived(msg.frame?race:sample.race);
  const driver=$derived(grid?.entries.find(e=>e.id===grid.driverId));
  const extra=WIDGETS.filter(w=>!catalog.some(c=>c.id===w.id));
  function flip(id:PanelId) {layout[id].visible=!layout[id].visible;save()}
  function persist(){queueMicrotask(save)}
  function storePit(){queueMicrotask(savePit)}
</script>
<div class="shell">
  <aside>
    <div class="brand"><i></i>TEREMETY</div>
    <small>WORKSPACE</small>
    {#each nav as [name,Icon]}
      <button class:chosen={page===name} disabled={tape.active && !["Replay","Analysis","Tyres"].includes(name)} onclick={()=>{if(tape.active)tape.playing=false;page=name}}><Icon size={18}/>{name}</button>
    {/each}
    <div class="foot"><Radio size={16}/> LMU · v{version}</div>
  </aside>
  <main>
    <header>
      {#if tape.active}
        <strong style="color:#ffbf62">REPLAY MODE</strong>
        <button onclick={()=>{page="Replay";void closeReplay()}}>Exit Replay</button>
      {:else}
      {#if tape.recording}<strong style="color:#ff7979">● REC</strong>{/if}
      <span class="link" class:online={msg.frame}><i></i>{ui.mock?"Mock · Connected to LMU":msg.state==="live"?"LMU connected":msg.state==="waiting"?"Waiting for LMU":msg.state}</span>
      <span class="version">v{version}</span>
      {#if !web&&tape.message&&!tape.recording&&page!=="Replay"}<small role="status">{tape.message}</small>{/if}
      {@render updates()}
      <button disabled={tape.recording||tape.busy} class:chosen={ui.mock} onclick={toggle}><Play size={14}/> Demo Mode</button>
      <button class="primary" onclick={edit}><Move size={15}/> Edit Layout Mode</button>
      {/if}
    </header>
    <article>
      {#if ui.duplicate||ui.conflicts}
        <div role="alert" style="padding:12px;background:#352819;color:#ffcd82;border-left:3px solid #ffb855">
          {#if ui.duplicate}<strong>Another Teremety instance is running. Quit the extra copy from the tray, then restart.</strong>{/if}
          {#if ui.conflicts}
            <div>Hotkeys unavailable · {["E","H","D","T","R"].filter((_,i)=>(ui.conflicts??0)&(1<<i)).map(k=>"Ctrl+Shift+"+k).join(", ")}.
            Check shortcut conflicts. Use Edit Layout Mode, Show HUD, the tray launcher, Replay or Diagnostics → Start Recording.</div>
          {/if}
        </div>
      {/if}
      <div class="heading"><h1>{page}</h1>
        {#if !tape.active}<button onclick={show}><Monitor size={16}/>{web?"Preview HUD":"Show HUD"}</button>{/if}
      </div>
      {#if page==="Overlays"}
        <div class="hero">
          <small>{msg.frame ? ui.mock?"DEMO SESSION":"LIVE SESSION":"SAMPLE PREVIEW"}</small>
          <h2>{grid?.track??"Le Mans Ultimate"}</h2>
          <span>{driver?.car??"Waiting for scoring"} · {driver?.class??"—"}</span>
        </div>
        <div class="heading"><h3>{settings.profile} layout</h3><span>{catalog.filter(c=>layout[c.id].visible).length} / {catalog.length} enabled</span></div>
        <div class="cards">
          {#each catalog as {id,title,icon:Icon}}
            {@const cfg=layout[id]}
            <section>
              <div class="title"><Icon size={18}/>{title}
                <button role="switch" aria-label={title} aria-checked={cfg.visible} onclick={()=>flip(id)}></button>
              </div>
              <div class="sample" class:disabled={!cfg.visible}>
                <div class="tile" data-theme={cfg.theme} style:zoom={(id==="inputs" ? .50 : id==="standings" ? .61 : id==="tyres"||id==="relative" ? .79:.87)*(cfg.scale??settings.scale)}
                  style:background={'rgba(var(--surface,11,14,20),'+(cfg.opacity??settings.opacity)/100+')'}>
                  {#if id!=="inputs" || !preview}<Panel {id} {f} race={grid} sample={msg.state!=="live"}/>{/if}
                </div>
              </div>
              <footer>
                <button onclick={()=>preview=id}><Eye size={15}/> Preview</button>
                <button class:chosen={expanded===id} onclick={()=>expanded=expanded===id?null:id}><SlidersHorizontal size={15}/> Configure</button>
              </footer>
              {#if expanded===id}
                <div class="config">
                  {#if id==="liveDelta"}
                    <label>Reference<select bind:value={settings.reference} onchange={persist}>
                      <option>Session Best</option><option>Personal Best</option><option>Demo Best</option>
                    </select></label>
                  {/if}
                  <label>Scale · {Math.round((cfg.scale??settings.scale)*100)}%
                    <input type="range" min=".5" max="1.5" step=".05" value={cfg.scale??settings.scale} oninput={e=>{cfg.scale=+e.currentTarget.value;save()}}/></label>
                  <label>Opacity · {cfg.opacity??settings.opacity}%
                    <input type="range" min="0" max="100" value={cfg.opacity??settings.opacity} oninput={e=>{cfg.opacity=+e.currentTarget.value;save()}}/></label>
                  <label>Theme <select value={cfg.theme??"Carbon"} onchange={e=>{cfg.theme=e.currentTarget.value;save()}}><option>Carbon</option><option>Ice</option><option>Amber</option></select></label>
                </div>
              {/if}
            </section>
          {/each}
        </div>
      {:else if page==="Tyres"}
        <Tyres mock={ui.mock}/>
      {:else if page==="Replay"}
        <Replay {race} mock={ui.mock} compare={()=>{tape.playing=false;page="Analysis"}}/>
      {:else if page==="Strategy"}
        <Strategy mock={ui.mock}/>
      {:else if page==="Analysis"}
        <Analysis mock={ui.mock} {web}/>
      {:else if page==="Layouts"}
        <section class="box">
          <h3>Active layout · {settings.profile}</h3>
          {#each profiles as profile}<button class:chosen={profile===settings.profile} onclick={()=>{settings.auto=false;selectProfile(profile);save()}}>{profile}</button>{/each}
          <label>Switch with live session <input type="checkbox" bind:checked={settings.auto} onchange={persist}/></label>
          <button onclick={reset}>Reset current layout</button>
          <h3>Additional overlays</h3>
          {#each extra as item}<label>{item.name}<input type="checkbox" bind:checked={layout[item.id].visible} onchange={persist}/></label>{/each}
        </section>
      {:else if page==="Settings"}
        <section class="box"><h3>Pit estimates</h3>
          {#if race && msg.state==="live"}
            <label>{race.track} · Brake marker (m from start)
              <input type="number" min="0" max={race.length-1} bind:value={pit.markers[trackKey(race)]} onchange={storePit}/></label>
          {:else}<p>Connect on track to set a brake marker. Monza demo uses 5,660 m.</p>{/if}
          <label>Planned fuel (L)<input type="number" min="0" max="250" bind:value={pit.litres} onchange={storePit}/></label>
          <label>Refuel rate (L/s)<input type="number" min="0.1" step=".1" bind:value={pit.rate} onchange={storePit}/></label>
          <label>Tyre change (s)<input type="number" min="0" bind:value={pit.tyreSeconds} onchange={storePit}/></label>
          <label>Refresh Rate<select bind:value={settings.refresh} onchange={persist}>
            <option value={30}>30 Hz (Low CPU)</option>
            <option value={60}>60 Hz (Smooth)</option>
          </select></label>
          <label>Fuel reserve (laps)<select bind:value={settings.reserve} onchange={persist}>{#each [0,.5,1,1.5,2] as value}<option {value}>{value}</option>{/each}</select></label>
          <label>Class standings only<input type="checkbox" bind:checked={settings.classOnly} onchange={persist}/></label>
          <label>Thai spotter<input type="checkbox" bind:checked={settings.voice} onchange={persist}/></label>
          <label>Radar range (m)<select bind:value={settings.range} onchange={persist}>{#each [10,15,25,50] as value}<option {value}>{value}</option>{/each}</select></label>
          {@render tools()}
        </section>
      {:else}
        <Recorder {web}/>
        <section class="box"><h3>LMU_Data</h3>
          <p>{web?"Browser preview · Shared memory unavailable":ui.mock?"Simulator active · Switch off Demo Mode to probe LMU_Data":msg.detail}</p>
          <div>Link <b>{msg.state}</b></div><div>Scored cars <b>{race?.entries.length??0}</b></div>
          <div>Session time <b>{race?.elapsed.toFixed(1)??"—"} s</b></div>
          <div>Tyre readings <b>{msg.frame?.tyres.length??0}</b></div>
          {#if race?.rawFlags}
            {@const raw=race.rawFlags}
            <p>{race.flag} · Phase {raw.gamePhase} · Yellow state {raw.yellowFlagState} · Sectors {raw.sectorFlag.join(" / ")} · Under yellow {raw.underYellow} · Vehicle flag {raw.vehicleFlag}</p>
          {/if}
          <div>Updater <b>{ui.updates_enabled?"Configured":"Preview / unsigned"}</b></div>
          <p>{settings.error}</p>
        </section>
      {/if}
    </article>
  </main>
</div>
{#if preview}
  {@const cfg=layout[preview]}
  <div class="backdrop">
    <button onclick={()=>preview=null}><X size={18}/> Close preview</button>
    <div class="tile" data-theme={cfg.theme} style:zoom={cfg.scale??settings.scale} style:background={'rgba(var(--surface,11,14,20),'+(cfg.opacity??settings.opacity)/100+')'}>
      <Panel id={preview} {f} race={grid} sample={msg.state!=="live"}/>
    </div>
  </div>
{/if}
