<script lang="ts">
  import Widget from "../lib/Widget.svelte";
  import { settings, sessionProfile } from "../lib/layout.svelte";
  import { overlap, strategy, time } from "../lib/race";
  import type { Frame, Race } from "../lib/types";

  import { Circuit } from "../lib/circuit";
  let {race, f, edit, demo}: {race: Race | null; f: Frame | null; edit: boolean; demo: boolean} = $props();
  const circuit = new Circuit();
  let map = $state.raw<ReturnType<Circuit["update"]>>(null);
  $effect(() => { map = race ? circuit.update(race, demo) : null; });
  const me = $derived(race?.entries.find(e => e.id === race?.driverId));
  const grid = $derived(race?.entries.filter(e => !settings.classOnly || e.class === me?.class) ?? []);
  const start = $derived(Math.max(0, Math.min(grid.findIndex(row => row === me) - 3, grid.length - 7)));
  const plan = $derived(strategy(race?.plannedLaps ?? null, f?.fuel, settings.reserve));
  const nearby = $derived(race?.contacts.filter(c => Math.hypot(c.right, c.ahead) <= settings.range) ?? []);
  const warning = $derived(overlap(race));
  const scale = $derived(70 / settings.range);
  const number = (value: number | null | undefined) => value != null && Number.isFinite(value) ? value.toFixed(1) : "—";
</script>

{#if race || edit}
  <Widget id="session" {edit}>
    <div class="session">
      {#if race}
        <b>{race.session === 9 ? "Warmup" : sessionProfile(race.session)} · L{race.lap}</b>
        <span>{time(race.remaining)}</span>
        <strong class:green={race.flag === "GREEN"} class:blue={race.flag === "BLUE"}>{race.flag}</strong>
      {:else}Session · Flags · Time{/if}
    </div>
  </Widget>
  <Widget id="standings" {edit}>
    <table>
      <thead><tr><th>{settings.classOnly ? "Cls" : "P"}</th><th>Driver</th><th>Last</th><th>Best</th><th>Pits</th></tr></thead>
      <tbody>
        {#each grid.slice(start, start+7) as row,i}
          <tr class:player={row === me}>
            <td>{settings.classOnly ? start+i+1 : row.place}</td>
            <td>{row.name}</td>
            <td>{row.status === 2 ? "DNF" : row.status === 3 ? "DQ" : row.inPits ? "PIT" : time(row.last,true)}</td>
            <td>{time(row.best,true)}</td>
            <td>{row.pits}{#if row.penalties > 0} <strong>!{row.penalties}</strong>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </Widget>
  <Widget id="strategy" {edit}>
    <div class="strategy">
      <b>Stint range <span>{number(plan?.range)} laps</span></b>
      <div>To finish ~ <span>{number(race?.plannedLaps)} laps</span></div>
      <div>Target (+{settings.reserve} lap) <span>{number(plan?.need)} L</span></div>
      <div>Total to add <span>{number(plan?.add)} L</span></div>
      <div>Fuel stops (min) <span>{plan?.stops ?? "—"}</span></div>
      <div>Save to skip fuel <span>{number(plan?.save)} L/lap</span></div>
    </div>
  </Widget>
  <Widget id="map" {edit}>
    <b>{race?.track ?? "Track map"}</b>
    {#if map && map.coverage < 100}<small> · Mapping {map.coverage}%</small>{/if}
    <svg width="250" height="160" style="display:block" aria-label="Live track map">
      {#if map}
        <path d={map.path} stroke="#8291a2" stroke-width="4" stroke-linecap="round" fill="none"/>
        {#each map.markers as car}
          <circle cx={car.x} cy={car.y} r={car.id === race?.driverId ? 5 : 3.5}
            stroke="#121822" fill={car.id === race?.driverId ? "white" : car.carClass === me?.class ? "var(--accent)" : "var(--warn)"}/>
        {/each}
      {/if}
    </svg>
  </Widget>
  <Widget id="track" {edit}>
    <b>{race?.track ?? "Track position"}</b>
    <div class="strip">
      {#each race?.entries ?? [] as car}
        {#if car.progress != null && !car.inPits && car.status < 2}
          <i class:player={car === me} class:same={car.class === me?.class} style:left={car.progress*100+"%"}></i>
        {/if}
      {/each}
    </div>
  </Widget>
{/if}

{#if edit || nearby.length}
  <Widget id="radar" {edit}>
    <div class="radar">
      <b>{warning || (settings.range + " m")}</b>
      <i class="player" style:width={Math.max(6,scale*2)+"px"} style:height={Math.max(10,scale*4.8)+"px"}></i>
      {#each nearby as car}
        <i class:same={car.class === me?.class} style="left:{76+car.right*scale}px;top:{76-car.ahead*scale}px;transform:translate(-50%,-50%) rotate({car.angle}rad);width:{Math.max(6,scale*2)}px;height:{Math.max(10,scale*4.8)}px"></i>
      {/each}
    </div>
  </Widget>
{/if}

<style>
  .session, .strategy > * {display:flex;align-items:center;justify-content:space-between;gap:10px}
  .session {min-width:235px;font-size:14px}
  .strategy {width:196px;font-size:13px;line-height:1.55}
  strong,.radar b {color:var(--warn)}
  .green {color:var(--good)}
  .blue {color:var(--accent)}
  table {font-size:13px;text-align:right;border-spacing:0 3px}
  th {color:var(--dim)}
  td,th {padding:0 5px}
  td:nth-child(2),th:nth-child(2) {max-width:110px;text-align:left;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  tr.player {background:#245589}
  .strip {width:280px;height:4px;background:var(--dim);margin:12px 0 6px;position:relative}
  .radar {position:relative;width:152px;height:152px;border-radius:50%;box-shadow:inset 0 0 0 1px var(--line);text-align:center}
  i {position:absolute;top:50%;left:50%;transform:translate(-50%,-50%);background:var(--warn);border-radius:3px;width:6px;height:10px}
  .same {background:var(--accent)}
  i.player {background:white;z-index:1}
  .strip i.player {height:18px}
</style>
