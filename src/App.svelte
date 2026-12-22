<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {attachRecorder,debug} from "./lib/recorder.svelte";
  import {probe} from "./lib/profiler";
  import {attachSessions,scoring,collect,tape,start as startSession,stop as stopSession} from "./lib/replay.svelte";
  import {sampleTyres,attachTyres} from "./lib/tyres.svelte";
  import Launcher from "./Launcher.svelte";
  import {pit,desk,startStrategy} from "./lib/pit.svelte";
  import {demo} from "./lib/demo";
  import {feed,receive,type Packet} from "./lib/inputs.svelte";
  import {catalog} from "./lib/catalog";
  import Panel from "./widgets/Panel.svelte";

  import metadata from "../package.json";
  import "./launcher.css";
  import { getVersion } from "@tauri-apps/api/app";
  import { listen, emitTo } from "@tauri-apps/api/event";
  import { check, type Update } from "@tauri-apps/plugin-updater";
  import Widget from "./lib/Widget.svelte";
  import { layout, reset, settings, selectProfile, sessionProfile } from "./lib/layout.svelte";
  import type { Message, UiState, Race } from "./lib/types";
  import { overlap, time } from "./lib/race";
  import { History } from "./lib/history";
  import RacePanels from "./widgets/RacePanels.svelte";
  import Compare from "./widgets/Compare.svelte";
  let comparing = $state(false);
  import Delta from "./widgets/Delta.svelte";
  import GearRpm from "./widgets/GearRpm.svelte";

  const web = !isTauri();
  const launcher = web || getCurrentWindow().label === "launcher";
  let webHud = $state(false);
  let sessionRec=$state(false);
  let sessionHint=$state("");
  let hintTimer:ReturnType<typeof setTimeout>|undefined;
  let togglePending=false;
  async function toggleSession(){
    if(!launcher||togglePending||tape.active||tape.busy)return;
    togglePending=true;
    try{
      if(tape.recording)await stopSession();
      else await startSession(ui.mock?demo((performance.now()-feed.epoch)/1000,pit.scenario).race:
        msg.state==="live"?race:null,ui.mock,feed.epoch);
      if(!tape.recording)await emitTo("overlay","session-hint",tape.message);
    }finally{togglePending=false}
  }
  $effect(()=>{
    if(!web&&launcher)void emitTo("overlay","session-rec",tape.recording);
  });

  const preview = demo(2);

  async function setDemo() {
    if (!web) return invoke("set_mock",{mock:!ui.mock});
    ui.mock = !ui.mock;
    if (!ui.mock) {
      msg = {state:"waiting",detail:"Browser preview",frame:null};
      onRace(null);
    }
  }
  function setEdit(edit:boolean) {
    if (!web) return invoke("set_edit_mode",{edit});
    ui.edit = edit;
    webHud = true;
  }
  function control(visible:boolean) {
    if(!web) return invoke("show_launcher",{visible});
    webHud = !visible;
    ui.edit = false;
  }

  let msg = $state.raw<Message>({ state: "waiting", detail: "Starting", frame: null });
  let race = $state.raw<Race | null>(null);
  const history = new History();
  let samples = $state(0);
  let laps = $state.raw(history.laps);
  let exporting = $state(false);
  let exportStatus = $state("");

  async function exportCsv() {
    exporting = true;
    try {
      if (web) {
        const csv = ["session_s,lap,distance_m,speed_kmh,gear,rpm,throttle,brake,steering,fuel_l,demo", ...history.rows().map(row=>row.join(","))].join("\n");
        const link=document.createElement("a");
        link.href=URL.createObjectURL(new Blob([csv],{type:"text/csv"}));
        link.download="telemetry.csv";
        link.click();
        setTimeout(()=>URL.revokeObjectURL(link.href),1000);
      } else exportStatus = await invoke<string>("export_csv", { rows: history.rows() });
    } catch (error) {
      exportStatus = "Export failed: " + String(error);
    } finally {
      exporting = false;
    }
  }
  let previousWarning = "";
  function onRace(next: Race | null) {
    race = next;
    if (launcher && race && msg.frame) {
      history.record(race, msg.frame, msg.state === "mock");
      samples = history.count;
      laps = history.laps;
    }
    if (!launcher && settings.auto && race && !ui.edit && msg.state === "live") {
      selectProfile(sessionProfile(race.session));
    }
    const warning = overlap(next);
    if ((!launcher || webHud) && settings.voice && warning && previousWarning !== warning && window.speechSynthesis && window.SpeechSynthesisUtterance) {
      const speech = new SpeechSynthesisUtterance(warning === "BOTH" ? "รถทั้งสองข้าง" : warning === "LEFT" ? "รถด้านซ้าย" : "รถด้านขวา");
      speech.lang = "th-TH";
      speechSynthesis.cancel();
      speechSynthesis.speak(speech);
    }
    previousWarning = warning;
  }
  let ui = $state<UiState>({ edit: false, mock: false, updates_enabled: false });
  let update = $state.raw<Update | null>(null);
  let updateBusy = $state(false);
  let updateStatus = $state("");
  let appVersion = $state(metadata.version);
  const autoKey = "teremety.autoUpdate";
  let automatic = $state(false);
  let downloaded = false;

  function toggleAutomatic() {
    try {
      localStorage.setItem(autoKey, String(!automatic));
      automatic = !automatic;
    } catch {
      updateStatus = "Couldn't save update settings.";
    }
  }

  async function checkForUpdates() {
    if (!ui.updates_enabled) {
      updateStatus = web ? "Install the desktop release to check for updates." : "Updates require a signed release build.";
      return;
    }
    if (updateBusy) return;
    updateBusy = true;
    updateStatus = "Checking for updates…";
    try {
      const previous = update;
      update = null;
      downloaded = false;
      await previous?.close();
      update = await check({ timeout: 15_000 });
      updateStatus = update ? `Version ${update.version} is available.` : "Teremety is up to date.";
    } catch (error) {
      console.error("Update check failed", error);
      updateStatus = "Couldn't check for updates. Try again later.";
    } finally {
      updateBusy = false;
    }
  }

  async function installUpdate(unattended = false) {
    if (!update || updateBusy) return;
    updateBusy = true;
    updateStatus = `Downloading version ${update.version}…`;
    try {
      if (!downloaded) {
        await update.download(undefined, { timeout: 300_000 });
        downloaded = true;
      }
      if (unattended && (!automatic || ui.edit || !(await invoke<boolean>("can_auto_update")))) {
        updateStatus = "Update ready. Install when you're finished driving.";
        return;
      }
      updateStatus = "Installing update…";
      downloaded = false;
      await update.install();
    } catch (error) {
      console.error("Update installation failed", error);
      updateStatus = "Couldn't install the update. Try again later.";
    } finally {
      updateBusy = false;
    }
  }

  $effect(()=>{
    if(web || launcher) return;
    const enabled=ui.hud && !ui.mock && layout.liveDelta.visible && settings.reference!=="Demo Best";
    void invoke("delta_mode",{mode:enabled?(settings.reference==="Personal Best"?2:1):0});
  });
  $effect(()=>{
    const panel=launcher && !webHud;
    const visible=layout.fuel.visible || layout.pit.visible;
    if(!feed.active || tape.active) return;
    if(panel ? !(desk.page==="Strategy" || (desk.page==="Overlays" && visible))
      : !(visible || layout.strategy.visible)) return;
    return untrack(()=>startStrategy(()=>({r:race,f:msg.frame,mock:ui.mock,margin:settings.reserve})));
  });
  $effect(()=>{
    if(web||(!launcher&&(!ui.hud||ui.mock||tape.active||!layout.tyres.visible)))return;
    return attachTyres(launcher);
  });
  let documentVisible=$state(!document.hidden);
  $effect(()=>{
    feed.active=documentVisible && (web || (launcher ? !ui.panel_hidden : !!ui.hud))
      && (ui.mock || msg.state==="live");
    feed.mock=ui.mock;
  });
  $effect(()=>{
    if(web) return;
    if(!feed.active) receive(null);
    const rate=feed.active && !feed.mock && feed.consumers ? settings.refresh : 0;
    void invoke("input_rate",{rate}).catch(console.error);
  });
  $effect(()=>{
    if(!ui.mock || !feed.active || tape.active) return;
    function updateDemo(){
      const data=demo((performance.now()-feed.epoch)/1000,pit.scenario);
      msg={state:"mock",detail:"Monza demo",frame:data.frame};
      onRace(data.race);
    }
    untrack(updateDemo);
    const timer=setInterval(updateDemo,100);
    return ()=>clearInterval(timer);
  });
  onMount(() => {
    const visibility=()=>documentVisible=!document.hidden;
    document.addEventListener("visibilitychange",visibility);
    if(web) {
      ui.mock=true;
      return ()=>document.removeEventListener("visibilitychange",visibility);
    }
    const disposeSessions=launcher?attachSessions():null;
    const detach=attachRecorder(launcher,()=>ui);
    getVersion().then((version) => (appVersion = version));
    const unlisten = [
      listen("session-toggle",()=>void toggleSession()),
      listen<boolean>("session-rec",e=>{if(!launcher)sessionRec=e.payload}),
      listen<string>("session-hint",e=>{
        if(launcher)return;
        clearTimeout(hintTimer);sessionHint=e.payload;
        hintTimer=setTimeout(()=>sessionHint="",4000);
      }),
      listen<Packet>(launcher?"launcher-inputs":"hud-inputs", e=>{if (!ui.mock&&!tape.active){receive(e.payload);if(launcher)collect(e.payload)}}),
      listen<Message>("telemetry", (e) => {
        if(tape.active || ui.mock || e.payload.state==="mock") return;
        msg = e.payload;
        if(!msg.frame) receive(null);
        if (!msg.frame) onRace(null);
      }),
      listen<Race | null>("race", (e) => {if(!ui.mock&&!tape.active){onRace(e.payload);if(launcher){
          scoring(e.payload,msg,false,feed.epoch);
          if(layout.tyres.visible&&msg.state==="live"&&e.payload&&msg.frame)
            sampleTyres(e.payload,msg.frame,!!ui.hud);
        }}}),
      listen("check-updates",()=>{if(launcher) void checkForUpdates()}),
      listen<UiState>("ui-state", (e) => {
        if (ui.mock !== e.payload.mock) {
          receive(null);
          msg = {state:"waiting", detail:"Switching data source", frame:null};
          onRace(null);
        }
        probe?.visibility(!!e.payload.hud);
        ui = e.payload;
        if (!ui.edit) comparing = false;
      }),
      listen("reset-layout", reset),
    ];
    invoke<UiState>("get_ui_state").then(async (s) => {
      ui = s;
      if (!launcher || !s.updates_enabled) return;
      try {
        automatic = localStorage.getItem(autoKey) === "true";
      } catch {
        automatic = false;
      }
      await checkForUpdates();
      if (update && automatic && !ui.edit && await invoke<boolean>("can_auto_update")) {
        await installUpdate(true);
      }
    });
    return () => {
      document.removeEventListener("visibilitychange",visibility);
      clearTimeout(hintTimer);
      disposeSessions?.();detach();
      unlisten.forEach((p) => p.then((off) => off()));
    };
  });
</script>

{#if !web && (launcher ? ui.panel_hidden : !ui.hud)}
  <!-- Continue lap recording without updating a hidden view. -->
{:else if launcher && !webHud}
  <Launcher {msg} {race} {ui} version={appVersion} edit={()=>setEdit(true)} toggle={setDemo} show={()=>control(false)} {web}>
    {#snippet updates()}
      <button disabled={updateBusy} onclick={checkForUpdates}>Check for Updates</button>
      {#if updateStatus}
        <div class="notice" role="status">{updateStatus}
          {#if update}<button disabled={updateBusy} onclick={()=>installUpdate()}>Install & restart</button>{/if}
          <button onclick={()=>updateStatus=""}>Dismiss</button>
        </div>
      {/if}
    {/snippet}
    {#snippet tools()}
      <h3>Recording & updates</h3>
      <button disabled={!samples || exporting} onclick={exportCsv}>Export CSV ({samples})</button>
      <button disabled={!samples} onclick={()=>comparing=true}>Compare laps</button>
      {#if ui.updates_enabled}
        <button class:chosen={automatic} onclick={toggleAutomatic}>Auto-install on startup · {automatic?"On":"Off"}</button>
      {/if}
      <p>{exportStatus}</p>
      {#if laps.length}<p>Recent laps · {laps.slice(-5).map(l=>"L"+l.lap+" "+time(l.seconds,true)).join(" · ")}</p>{/if}
    {/snippet}
  </Launcher>
  {#if comparing}<Compare {history} close={()=>comparing=false}/>{/if}
{:else}
  {#if sessionRec||sessionHint}<div class="rec" style="top:48px">{sessionRec?"● REC · Replay":sessionHint}</div>{/if}
  {#if debug.phase}<div class="rec">{debug.phase} · {debug.progress}s</div>{/if}
  {#if web || ui.mock || ui.edit}<div class="track-bg"></div>{/if}
  {#if msg.frame || ui.edit || web}
    {#each catalog as {id}}
      <Widget {id} edit={ui.edit}>
        <Panel {id} f={msg.frame??preview.frame} race={msg.frame?race:preview.race} sample={!msg.frame || ui.mock}/>
      </Widget>
    {/each}
    <Widget id="delta" edit={ui.edit}><Delta f={msg.frame}/></Widget>
    <Widget id="gear" edit={ui.edit}><GearRpm f={msg.frame}/></Widget>
    <RacePanels {race} f={msg.frame} edit={ui.edit} demo={ui.mock}/>
  {/if}
  {#if ui.edit || web || ui.mock || !msg.frame}
    <div class="dock">
      {ui.mock?"DEMO · MONZA":web?"Web preview":msg.detail}
      {#if ui.edit || web}
        <button onclick={()=>setEdit(!ui.edit)}>{ui.edit?"Done":"Edit Layout Mode"}</button>
        <button onclick={()=>control(true)}>Launcher</button>
      {:else} · Ctrl+Shift+E{/if}
    </div>
  {/if}
{/if}

<style>
  .rec {position:fixed;right:14px;top:14px;z-index:100;pointer-events:none;color:white;background:#111822e6;font-size:12px;padding:6px 10px;border-radius:6px;border-left:3px solid #ff455e}
  .dock,.notice {display:flex;align-items:center;gap:10px;background:#131822ed;color:white;z-index:30;font-size:13px;padding:7px 12px;border:1px solid #33536b;border-radius:8px}
  .dock {position:fixed;bottom:6px;left:50%;transform:translateX(-50%)}
  .notice {order:9;flex:1 0 100%;justify-content:center}
</style>
