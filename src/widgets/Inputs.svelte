<script lang="ts">
  import type {Frame} from "../lib/types";
  import {trace,exampleTrace} from "../lib/inputs.svelte";
  let {f, sample}: {f:Frame;sample:boolean}=$props();
  const paths=$derived(sample && !trace.gas ? exampleTrace : trace);
  const pedals=$derived([
    {name:"Clutch",value:f.clutch,color:"#7bcfff"},
    {name:"Brake",value:f.brake,color:"#ff384b"},
    {name:"Throttle",value:f.throttle,color:"#26e762"}
  ]);
</script>

<div class="inputs">
  <strong>{f.gear<0?"R":f.gear||"N"}</strong>
  <div class="speed"><b>{Math.round(f.speedKmh)}</b><small>KPH</small>
    <div><span class:active={f.absActive}>ABS</span> <span class:active={f.tcActive}>TC</span></div>
  </div>
  <div class="wheel">
    <svg viewBox="0 0 80 80" style:transform={'rotate('+f.steeringDeg+'deg)'} aria-label="Steering wheel">
      <circle cx="40" cy="40" r="35" fill="none" stroke="#a8b8c9" stroke-width="6"/>
      <path d="M5 33 Q40 43 75 33 M40 40 L40 75" stroke="#a8b8c9" stroke-width="7" fill="none"/>
      <circle cx="40" cy="40" r="10" fill="#a8b8c9"/>
      <path d="M36 5 H44" stroke="#ff455e" stroke-width="7"/>
    </svg>
    {Math.round(f.steeringDeg)}°
  </div>
  <svg class="plot" viewBox="0 0 270 82" aria-label="Six seconds of pedal inputs">
    <path d="M0 21H270 M0 41H270 M0 61H270" stroke="#ffffff33" stroke-dasharray="4 4"/>
    <path d="M45 0V82 M90 0V82 M135 0V82 M180 0V82 M225 0V82" stroke="#ffffff15"/>
    <g fill="none" stroke-width="2" stroke-linejoin="round">
      <path d={paths.gas} stroke="#26e762"/>
      <path d={paths.brake} stroke="#ff384b"/>
      <path d={paths.abs} stroke="#ffbe39"/>
    </g>
  </svg>
  {#each pedals as pedal}
    <div class="pedal" title={pedal.name} aria-label={pedal.name}>
      {pedal.value==null?"—":Math.round(100*pedal.value)}
      <div class="bar"><i style:height={(pedal.value??0)*100+"%"} style:background-color={pedal.color}></i></div>
    </div>
  {/each}
</div>
<style>
  .inputs {display:flex;align-items:center;justify-content:space-between;gap:6px;font:bold 13px Consolas,monospace;color:#eff6ff;height:90px}
  strong {font:italic 900 56px/1 Arial,sans-serif;color:#ffbd3c;width:43px;text-align:center}
  .speed,.wheel,.pedal {text-align:center}
  .speed {width:60px}
  b {font-size:27px}
  small {display:block;color:#a8b8c9;letter-spacing:2px;margin:2px 0 7px}
  span {color:#78869a;font-size:11px}
  span.active {color:#ffc041}
  .wheel {width:75px;color:var(--tone,#91ccff)}
  .wheel svg {display:block;width:72px;margin:auto}
  .plot {width:270px;background:#ffffff05;border-inline:1px solid #ffffff25}
  .pedal {width:22px}
  .bar {position:relative;height:68px;margin-top:3px;background:#ffffff15;border-radius:2px;overflow:hidden}
  i {position:absolute;inset:auto 0 0;background-image:repeating-linear-gradient(-20deg,transparent 0 5px,#0001 5px 9px)}
</style>
