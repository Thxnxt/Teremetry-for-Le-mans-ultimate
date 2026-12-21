<script lang="ts">
  import {tape,player} from "../lib/replay.svelte";
  import {replayDelta} from "../lib/session";
  import {listen} from "@tauri-apps/api/event";
  import {isTauri} from "@tauri-apps/api/core";
  import {getCurrentWindow} from "@tauri-apps/api/window";
  import {demoDelta,demoLaps} from "../lib/demo";
  import {feed} from "../lib/inputs.svelte";
  import {layout,settings} from "../lib/layout.svelte";
  import {stamp,signed,type Delta} from "../lib/laps";
  let data=$state.raw<Delta|null>(null);
  const hud=isTauri() && getCurrentWindow().label==="overlay";
  const color=(v:number|null)=>v==null||Math.abs(v)<.005?"#afbdce":v<0?"#37ed99":"#ff5869";
  const hint=$derived(tape.active?"No complete reference":settings.reference==="Demo Best"?"Enable Demo Mode":hud?"Waiting for a valid lap":"Show HUD to compare");
  $effect(()=>{
    if(tape.active){data=player.row?replayDelta(player.row.index,player.laps.find(l=>l.valid)):null;return}
    data=null;
    if(!layout.liveDelta.visible || !feed.active)return;
    if(feed.mock){
      const ref=settings.reference==="Session Best"?demoLaps[0]:demoLaps[2];
      const epoch=feed.epoch;
      const update=()=>data=demoDelta((performance.now()-epoch)/1000,ref);
      update();
      const timer=setInterval(update,1000/30);
      return ()=>clearInterval(timer);
    }
    if(hud && settings.reference!=="Demo Best"){
      const off=listen<Delta|null>("lap-delta",e=>data=e.payload);
      return ()=>void off.then(stop=>stop());
    }
  });
</script>
<div class="delta">
  <div class="top"><b>LIVE DELTA</b><span>{tape.active?"Replay · First valid":(feed.mock?"Demo · ":"")+settings.reference}</span></div>
  <div class="times">
    <strong style:color={color(data?.[0]??null)}>{data?signed(data[0]):"—"}</strong>
    <div>{data?stamp(data[1]):hint}<small>{data?Math.abs(data[3])<.001?"STEADY":data[3]<0?"↘ GAINING":"↗ LOSING":"ESTIMATED LAP"}</small></div>
  </div>
  <div class="rail"><i style:background={color(data?.[0]??null)} style:transform={"scaleX("+Math.max(-1,Math.min(1,data?.[0]??0))+")"}></i></div>
  <div class="sectors">{#each [0,1,2] as i}
    {@const value=data?.[2][i]??null}
    <span>S{i+1} <b style:color={color(value)}>{signed(value)}</b></span>
  {/each}</div>
</div>
<style>
  .top,.sectors,.times{display:flex;justify-content:space-between;align-items:center}
  .top,.sectors{color:#a6b5c8;font-size:12px}
  .top b{color:var(--tone,#48dbff);letter-spacing:1.6px}
  .times{margin:4px 0;text-align:right;font-size:16px}
  strong{font-size:36px;letter-spacing:-1px}small{display:block;font-size:10px;color:#afbdce;letter-spacing:1px}
  .rail{height:6px;background:#ffffff19;position:relative;margin:0 0 10px}
  .rail:after{content:"";position:absolute;left:50%;height:10px;top:-2px;background:white;width:1px}
  i{display:block;width:50%;margin-left:50%;height:100%;transform-origin:left}
</style>
