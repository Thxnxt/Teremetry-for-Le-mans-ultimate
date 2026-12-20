<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getVersion } from "@tauri-apps/api/app";
  import { listen } from "@tauri-apps/api/event";
  import { check, type Update } from "@tauri-apps/plugin-updater";
  import Widget from "./lib/Widget.svelte";
  import { layout, reset, save, WIDGETS } from "./lib/layout.svelte";
  import type { Message, UiState } from "./lib/types";
  import Delta from "./widgets/Delta.svelte";
  import Fuel from "./widgets/Fuel.svelte";
  import GearRpm from "./widgets/GearRpm.svelte";
  import Inputs from "./widgets/Inputs.svelte";
  import Relative from "./widgets/Relative.svelte";
  import Tyres from "./widgets/Tyres.svelte";

  const panels = { delta: Delta, relative: Relative, tyres: Tyres, gear: GearRpm, inputs: Inputs, fuel: Fuel };

  let msg = $state.raw<Message>({ state: "waiting", detail: "Starting", frame: null });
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
      listen<Message>("telemetry", (e) => (msg = e.payload)),
      listen<UiState>("ui-state", (e) => (ui = e.payload)),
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
  {@const Panel = panels[id]}
  <Widget {id} edit={ui.edit}><Panel f={msg.frame} /></Widget>
{/each}

{#if ui.edit}
  <div class="toolbar">
    <b>Teremety {appVersion} · Edit mode</b>
    {#each WIDGETS as { id, name } (id)}
      <button class:on={layout[id].visible} onclick={() => { layout[id].visible = !layout[id].visible; save(); }}>{name}</button>
    {/each}
    <button class:on={ui.mock} onclick={() => invoke("set_mock", { mock: !ui.mock })}>Demo data</button>
    <button onclick={reset}>Reset</button>
    <button onclick={() => invoke("set_edit_mode", { edit: false })}>Done</button>
    <div class="status dim">{msg.state}: {msg.detail}</div>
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
    position: fixed; top: 40%; left: 50%; transform: translate(-50%, -50%);
    display: flex; flex-wrap: wrap; justify-content: center; align-items: center; gap: 6px; width: 560px;
    background: var(--bg); border: 1px solid var(--accent); border-radius: 10px; padding: 12px;
  }
  .status { width: 100%; text-align: center; font-size: 12px; }
  .updates { width: 100%; display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 6px; }
  .pill {
    position: fixed; top: 6px; left: 50%; transform: translateX(-50%); max-width: 80vw;
    background: var(--bg); border: 1px solid var(--line); border-radius: 20px; padding: 3px 12px; font-size: 12px;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .bad { border-color: var(--bad); }
</style>
