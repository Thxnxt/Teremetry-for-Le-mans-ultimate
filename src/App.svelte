<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getVersion } from "@tauri-apps/api/app";
  import { listen } from "@tauri-apps/api/event";
  import { check, type Update } from "@tauri-apps/plugin-updater";
  import Widget from "./lib/Widget.svelte";
  import { layout, reset, save, WIDGETS, settings, profiles, selectProfile, sessionProfile } from "./lib/layout.svelte";
  import type { Message, UiState, Race } from "./lib/types";
  import { overlap, time } from "./lib/race";
  import { History } from "./lib/history";
  import RacePanels from "./widgets/RacePanels.svelte";
  import Compare from "./widgets/Compare.svelte";
  let comparing = $state(false);
  import Delta from "./widgets/Delta.svelte";
  import Fuel from "./widgets/Fuel.svelte";
  import GearRpm from "./widgets/GearRpm.svelte";
  import Inputs from "./widgets/Inputs.svelte";
  import Relative from "./widgets/Relative.svelte";
  import Tyres from "./widgets/Tyres.svelte";

  const panels = { delta: Delta, relative: Relative, tyres: Tyres, gear: GearRpm, inputs: Inputs, fuel: Fuel };

  let msg = $state.raw<Message>({ state: "waiting", detail: "Starting", frame: null });
  let race = $state.raw<Race | null>(null);
  const history = new History();
  let samples = $state(0);
  let laps = $state.raw(history.laps);
  let exporting = $state(false);
  let exportStatus = $state("");
  let docked = $state(false);

  async function exportCsv() {
    exporting = true;
    try {
      exportStatus = await invoke<string>("export_csv", { rows: history.rows() });
    } catch (error) {
      exportStatus = "Export failed: " + String(error);
    } finally {
      exporting = false;
    }
  }
  let previousWarning = "";
  function onRace(next: Race | null) {
    race = next;
    if (race && msg.frame) {
      history.record(race, msg.frame, msg.state === "mock");
      samples = history.count;
      laps = history.laps;
    }
    if (settings.auto && race && !ui.edit && msg.state === "live") {
      selectProfile(sessionProfile(race.session));
    }
    const warning = overlap(next);
    if (settings.voice && warning && previousWarning !== warning && window.speechSynthesis && window.SpeechSynthesisUtterance) {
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
  let appVersion = $state("");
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

  onMount(() => {
    getVersion().then((version) => (appVersion = version));
    const unlisten = [
      listen<Message>("telemetry", (e) => {
        msg = e.payload;
        if (!msg.frame) onRace(null);
      }),
      listen<Race | null>("race", (e) => onRace(e.payload)),
      listen<UiState>("ui-state", (e) => {
        ui = e.payload;
        if (!ui.edit) comparing = false;
      }),
      listen("reset-layout", reset),
    ];
    invoke<UiState>("get_ui_state").then(async (s) => {
      ui = s;
      if (!s.updates_enabled) return;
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
    return () => unlisten.forEach((p) => p.then((off) => off()));
  });
</script>

{#each WIDGETS as { id } (id)}
  {#if id in panels}
    {@const Panel = panels[id as keyof typeof panels]}
    <Widget {id} edit={ui.edit}><Panel f={msg.frame} /></Widget>
  {/if}
{/each}
<RacePanels {race} f={msg.frame} edit={ui.edit} demo={msg.state === "mock"} />

{#if ui.edit}
  {#if comparing}
    <Compare {history} close={() => comparing = false}/>
  {:else}
  <div class="toolbar" class:docked>
    <b>Teremety {appVersion} · Edit mode</b>
    <button onclick={() => docked = !docked}>Move menu</button>
    {#each profiles as profile}
      <button class:on={settings.profile === profile} onclick={() => { settings.auto = false; selectProfile(profile); save(); }}>{profile}</button>
    {/each}
    <button class:on={settings.auto} onclick={() => { settings.auto = !settings.auto; save(); }}>Auto profile</button>
    <div class="status">{race?.track ?? "No track"} · {settings.profile} {settings.error}</div>
    {#each WIDGETS as { id, name } (id)}
      <button class:on={layout[id].visible} onclick={() => { layout[id].visible = !layout[id].visible; save(); }}>{name}</button>
    {/each}
    <div class="updates">
      <label>Scale <input type="range" min="0.6" max="1.5" step="0.05" bind:value={settings.scale} onchange={save}/></label>
      <label>Opacity <input type="range" min="20" max="100" bind:value={settings.opacity} onchange={save}/></label>
      <label>Radar <select bind:value={settings.range} onchange={() => queueMicrotask(save)}>
        {#each [10,15,25,50] as range}<option value={range}>{range} m</option>{/each}
      </select></label>
      <label>Reserve <select bind:value={settings.reserve} onchange={() => queueMicrotask(save)}>
        {#each [0,0.5,1,2] as value}<option {value}>{value} lap</option>{/each}
      </select></label>
      <button class:on={settings.classOnly} onclick={() => {settings.classOnly = !settings.classOnly; save();}}>Class only</button>
      <button class:on={settings.voice} onclick={() => {settings.voice = !settings.voice; save();}}>Thai spotter</button>
    </div>
    <button class:on={ui.mock} onclick={() => invoke("set_mock", { mock: !ui.mock })}>Demo data</button>
    <button onclick={reset}>Reset</button>
    <button disabled={!samples || exporting} onclick={exportCsv}>Export CSV ({samples})</button>
    <button disabled={!samples} onclick={() => comparing = true}>Compare laps</button>
    <button onclick={() => invoke("set_edit_mode", { edit: false })}>Done</button>
    <div class="status dim">{msg.state}: {msg.detail}</div>
    {#if laps.length}
      <div class="status">Recent laps · {laps.slice(-5).map(l => "L" + l.lap + " " + time(l.seconds,true)).join(" · ")}</div>
    {/if}
    {#if exportStatus}<div class="status">{exportStatus}</div>{/if}
    {#if ui.updates_enabled}
      <div class="updates">
        <span role="status">{updateStatus}</span>
        <button disabled={updateBusy} onclick={checkForUpdates}>Check for updates</button>
        {#if update}
          <button disabled={updateBusy} onclick={() => installUpdate()}>Install update &amp; restart</button>
        {/if}
        <button aria-pressed={automatic} class:on={automatic} onclick={toggleAutomatic}>
          Auto-install at startup when LMU telemetry is off · {automatic ? "On" : "Off"}
        </button>
      </div>
    {/if}
  </div>
  {/if}
{:else if msg.state !== "live"}
  <div class="pill" class:bad={msg.state === "mismatch"}>
    {#if msg.state === "mock"}DEMO DATA
    {:else if msg.state === "mismatch"}Layout not verified, telemetry hidden: {msg.detail}
    {:else}{msg.detail}{/if}
    {#if update} · Update {update.version} available{/if}
    <span class="dim"> · Ctrl+Shift+E to edit</span>
  </div>
{/if}

<style>
  .toolbar {
    z-index:10; max-width:96vw; max-height:75vh; overflow:auto;
    position: fixed; top: 40%; left: 50%; transform: translate(-50%, -50%);
    display: flex; flex-wrap: wrap; justify-content: center; align-items: center; gap: 6px; width: 560px;
    background: var(--bg); border: 1px solid var(--accent); border-radius: 10px; padding: 12px;
  }
  .toolbar.docked {left: 8px;top:8px;transform:none}
  .status { width: 100%; text-align: center; font-size: 12px; overflow-wrap:anywhere; }
  label {font-size:13px}
  input {vertical-align:middle;width:92px}
  .updates { width: 100%; display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 6px; }
  .pill {
    position: fixed; top: 6px; left: 50%; transform: translateX(-50%); max-width: 80vw;
    background: var(--bg); border: 1px solid var(--line); border-radius: 20px; padding: 3px 12px; font-size: 12px;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .bad { border-color: var(--bad); }
</style>
