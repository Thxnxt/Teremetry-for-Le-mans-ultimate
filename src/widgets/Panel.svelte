<script lang="ts">
  import {tape,player} from "../lib/replay.svelte";
  import {currentSummary} from "../lib/tyres.svelte";
  import {compound} from "../lib/tyres";
  import LiveDelta from "./LiveDelta.svelte";
  import Inputs from "./Inputs.svelte";
  import type {PanelId} from "../lib/catalog";
  import type {Frame,Race} from "../lib/types";
  import {settings} from "../lib/layout.svelte";
  import {time} from "../lib/race";
  import {outlook,pit,pitDistance} from "../lib/pit.svelte";
  let {id,f,race,sample=false}: {id:PanelId;f:Frame;race:Race|null;sample?:boolean}=$props();
  const me=$derived(race?.entries.find(c=>c.id===race?.driverId));
  const rows=$derived(race?.entries.filter(c=>!settings.classOnly || c.class===me?.class)??[]);
  const start=$derived(Math.max(0,Math.min(rows.findIndex(c=>c===me)-3,rows.length-7)));
  const distance=$derived(race ? pitDistance(race,sample):null);
  const d=$derived(tape.active?player.row?.service:outlook.data);
  const plan=$derived(d?.plan);
  const num=(n:number|null|undefined,d=1)=>n==null||!Number.isFinite(n)?"—":n.toFixed(d);
</script>

{#snippet badge(name:string)}
  {@const hyper = /hyp|lmh|lmdh/i.test(name)}
  <span class="badge" class:hyper>{hyper?"HYP":name.slice(0,5)}</span>
{/snippet}
{#snippet rivalRows(ahead:boolean)}
  {#each f.relative.filter(c=>(c.gapS>=0)===ahead) as car}
    <tr class:lap={car.lapDelta>0} class:back={car.lapDelta<0}>
      <td>{car.place}</td><td>{@render badge(car.class)}</td><td>{car.name}</td>
      <td>{car.inPits?"PIT":car.lapDelta ? (car.lapDelta>0?"+":"")+car.lapDelta+"L":""}</td>
      <td>{ahead?"+":""}{num(car.gapS,2)}</td>
    </tr>
  {/each}
{/snippet}
<div class="panel" class:horizontal={id==="inputs"} class:wide={id==="standings"}>
{#if id==="inputs"}
  <Inputs {f} {sample}/>
{:else if id==="liveDelta"}
  <LiveDelta/>
{:else if id==="fuel"}
  <div class="row"><b>{num(f.fuel.litres)} <small>L</small></b><span>{num(plan?.range??f.fuel.lapsLeft)} laps left</span></div>
  <div class="rail"><div style:width={Math.min(100,100*f.fuel.litres/f.fuel.capacity)+"%"}></div></div>
  <div class="row">Consumption <span>{num(f.fuel.perLap,2)} L/lap</span></div>
  <div class="row gold">Fuel to add <span>{num(plan?.next)} L</span></div>
  <div class="row">{plan?.ve?"VE "+num(f.fuel.energyPct)+"%":"VE: N/A · Fuel-only"} <span>{plan?.stops??"—"} {plan?.stops===1?"stop":"stops"}</span></div>
  {#if pit.extended}
    <div class="row">Skip stop <span>{plan?.save!=null?"−"+num(plan.save,2)+" L/lap":"N/A"}</span></div>
    <div class="row gold">Est. <span>{d?.call??"—"}</span></div>
  {/if}
{:else if id==="standings"}
  <table><thead><tr><th>P</th><th>Class</th><th>Driver</th><th>Car</th><th>Gap</th><th>Last</th><th>Pit</th></tr></thead>
  <tbody>{#each rows.slice(start,start+7) as car,i}
    <tr class:you={car===me}><td>{settings.classOnly?start+i+1:car.place}</td><td>{@render badge(car.class)}</td>
      <td title={car.name}>{car.name}</td><td title={car.car}>{car.car}</td>
      <td>{car.place===1?"—":car.lapsDown>0?"+"+car.lapsDown+"L":car.gap==null?"—":"+"+num(car.gap)}</td>
      <td>{time(car.last,true)}</td><td>{car.status===2?"DNF":car.status===3?"DQ":car.inPits?"PIT":car.pits}{car.penalties>0?"!":""}</td></tr>
  {:else}<tr><td colspan="7">Waiting for scoring</td></tr>{/each}</tbody></table>
{:else if id==="relative"}
  <table><tbody>
    {@render rivalRows(true)}
    <tr class="you"><td>{me?.place??"—"}</td><td>{@render badge(me?.class??"")}</td><td>You</td><td></td><td>0.00</td></tr>
    {@render rivalRows(false)}
  </tbody></table>
{:else if id==="tyres"}
  <div class="wheels">
    {#each f.tyres as tyre,i}
      {@const zones=i%2===0?[...tyre.tempsC].reverse():tyre.tempsC}
      <section>
        <div class="row"><span>{["FL","FR","RL","RR"][i]}</span>{tyre.flat?"Puncture / Flat":num(tyre.pressureKpa==null?null:tyre.pressureKpa/6.894757)+" psi"}</div>
        <div class="zones">{#each zones as temp,j}
          <span class:cold={temp<70} class:hot={temp>100}>{zones.length===3?"IMO"[j]:""} {num(temp,0)}°</span>
        {:else}—{/each}</div>
        <div class="row"><small>Wear {num(tyre.lifePct==null?null:100-tyre.lifePct,0)}%</small><small class="gold">BRK {num(tyre.brakeC,0)}°</small></div>
      </section>
    {/each}
  </div>
  {#if pit.extended}
    {@const tyre=tape.active?null:currentSummary(sample)?.limit}
    <div class="row">Limit {tyre?.name??"N/A"} · {tyre?.rate!=null?num(tyre.rate,2):"N/A"} %/lap <span>{compound(f.tyres[0])}</span></div>
    <small>Flatspot: N/A · 1.0 = new (assumed)</small>
  {/if}
{:else}
  <div class="row gold"><span>{me?.inPits?"IN PIT":"PIT BRAKE"}</span><b>{me?.inPits?"—":distance==null?"Set marker":num(distance,0)+" m"}</b></div>
  <div class="rail"><div style:width={distance==null||me?.inPits?"0%":Math.max(0,100-distance/10)+"%"} style="background:#ffb83e"></div></div>
  <div class="row">{(tape.active?player.row?.service?.seq:pit.sequential)?"Seq.":"Simul."} · {num(d?.fill)} L <span>~{num(d?.stop.stationary)} s service</span></div>
  <div class="row">Window <span>{plan?.earliest??"—"} → {plan?.recommended??"—"} → {plan?.stops?plan.latest:"—"}</span></div>
  <div class="row gold">Est. <span>{d?.call??"—"}</span></div>
  {#if pit.extended}
    <div class="row">Rejoin ~P{d?.rejoin?.position??"—"} <span>Loss {num(d?.loss)} s</span></div>
    <div class="row">Under / Over <span>{num(d?.battle?.under)} / {num(d?.battle?.over)} s</span></div>
  {/if}
{/if}
</div>

<style>
  .panel {width:296px;font:600 14px/1.3 Consolas,monospace;color:#f1f6ff}
  .wide {width:456px}
  .horizontal {width:570px}
  .row {display:flex;align-items:center;justify-content:space-between;gap:9px;margin:7px 0}
  .row span {color:var(--tone,#49dcff)}
  .gold,.gold span {color:#ffbd56}
  b {font-size:27px;line-height:1.2}
  small,th {font-size:12px;color:#afbed1}
  .rail {height:8px;position:relative;background:#344050;border-radius:3px}
  .rail div {height:100%;background:var(--tone,#49dcff);border-radius:inherit}
  table {width:100%;border-collapse:collapse;text-align:left}
  td,th {padding:3px 4px;max-width:105px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  td:last-child {text-align:right}
  tr:nth-child(even){background:#ffffff08}
  tr.you {background:#139ed345;color:var(--tone,#49dcff)}
  .back {color:#72aaff}.lap {color:#ff8089}
  .badge {font-size:11px;background:#168861;color:white;padding:2px 4px;border-radius:3px}
  .hyper {background:#cd384a}
  .wheels {display:grid;grid-template-columns:1fr 1fr;gap:5px 12px}
  .zones {display:flex;gap:2px;font-size:12px}
  .zones span {flex:1;text-align:center;background:#187454;border-radius:3px;padding:4px 0}
  .zones .cold {background:#265d97}.zones .hot {background:#ae3e37}
</style>
