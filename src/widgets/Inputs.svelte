<script lang="ts">
  import type {Frame} from "../lib/types";
  import {tape,player} from "../lib/replay.svelte";
  import {untrack} from "svelte";
  import {animate,feed,type Input} from "../lib/inputs.svelte";
  import {layout,settings} from "../lib/layout.svelte";
  let {f:base}: {f:Frame;sample:boolean}=$props();
  let canvas:HTMLCanvasElement;
  let current=$state.raw<Input|null>(null);
  const f=$derived(current??base);
  $effect(()=>{
    if(tape.active){
      const v=player.packet;
      if(v)current={speedKmh:v[0],gear:v[1],throttle:v[2],brake:v[3],clutch:v[4],steeringDeg:v[5],absActive:v[6],tcActive:v[7]};
      return;
    }
    if(!feed.active || !layout.inputs.visible) return;
    const rate=settings.refresh===30?30:60;
    const {mock,epoch}=feed;
    untrack(()=>feed.consumers++);
    const stop=animate(canvas,rate,mock,epoch,untrack(()=>base),v=>current=v);
    return ()=>{
      stop?.();
      canvas.width=canvas.width;
      current=null;
      feed.consumers--;
    };
  });
  $effect(()=>{
    if(!tape.active)return;
    const ctx=canvas.getContext("2d");
    if(!ctx)return;
    canvas.width=540;canvas.height=164;
    ctx.scale(2,2);ctx.lineWidth=2;
    const t=tape.pos;
    for(const i of [2,3]){
      ctx.strokeStyle=i===2?"#26e762":"#ff384b";ctx.beginPath();
      for(const p of player.trace)if(p[0]>=t-6000 && p[0]<=t)ctx.lineTo(270-(t-p[0])*.045,80-p[i+1]*.078);
      ctx.stroke();
    }
  });
  const pedals=[
    {name:"Clutch",key:"clutch",color:"#7bcfff"},
    {name:"Brake",key:"brake",color:"#ff384b"},
    {name:"Throttle",key:"throttle",color:"#26e762"}
  ] as const;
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
  <canvas bind:this={canvas} class="plot" aria-label="Six seconds of pedal inputs"></canvas>
  {#each pedals as pedal}
    {@const value=f[pedal.key]}
    <div class="pedal" title={pedal.name} aria-label={pedal.name}>
      {value==null?"—":Math.round(100*value)}
      <div class="bar"><i style:transform={"scaleY("+(value??0)+")"} style:background-color={pedal.color}></i></div>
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
  .plot {width:270px;height:82px;background:repeating-linear-gradient(90deg,#ffffff15 0 1px,transparent 1px 45px),repeating-linear-gradient(0deg,#ffffff20 0 1px,transparent 1px 20.5px),#ffffff05;border-inline:1px solid #ffffff25}
  .pedal {width:22px}
  .bar {position:relative;height:68px;margin-top:3px;background:#ffffff15;border-radius:2px;overflow:hidden}
  i {position:absolute;inset:0;transform-origin:bottom;background-image:repeating-linear-gradient(-20deg,transparent 0 5px,#0001 5px 9px)}
</style>
