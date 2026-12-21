<script lang="ts">
  import {invoke} from "@tauri-apps/api/core";
  import {listen} from "@tauri-apps/api/event";
  import {tape,player} from "../lib/replay.svelte";
  import {demoLaps} from "../lib/demo";
  import {highlights,signed,stamp,type Lap,type Point} from "../lib/laps";
  let {mock,web}:{mock:boolean;web:boolean}=$props();
  let laps=$state.raw<Lap[]>([]);
  let error=$state("");
  let ref=$state(0),cmp=$state(1);
  let canvas=$state<HTMLCanvasElement>();
  let width=$state(0);
  let left=$state(0),right=$state(1),cursor=$state(.125);
  let grab:{x:number;start:number;span:number;pan:boolean}|null=null;
  const a=$derived(laps[ref]),b=$derived(laps[cmp]);
  const changes=$derived(a&&b?highlights(a,b):[]);
  const cyan="#50dafa", gold="#ffbc57", muted="#99aac2";
  const height=486,margin=88;
  const tone=(v:number)=>v<0?"#43e8a0":v>0?"#ff7380":muted;
  function reset(){left=0;right=1;cursor=.125}
  $effect(()=>{
    let disposed=false,request=0;
    function show(list:Lap[]){
      laps=list;ref=0;cmp=1;reset();
    }
    if(tape.active){show(player.laps);return}
    if(mock){show(demoLaps);return}
    if(web){show([]);return}
    async function reload(){
      const id=++request;
      try{
        const list=await invoke<Lap[]>("session_laps");
        if(!disposed && id===request)show(list);
      }catch(e){error=String(e)}
    }
    const off=listen("laps-changed",reload);
    void reload();
    return ()=>{disposed=true;void off.then(stop=>stop())};
  });
  const traces=[
    {label:"Δ  s",field:"lapTime",scale:1,min:-1,max:1},
    {label:"km/h",field:"speedKph",scale:1,min:0,max:320},
    {label:"Gas %",field:"throttle",scale:100,min:0,max:100},
    {label:"Brake %",field:"brake",scale:100,min:0,max:100},
    {label:"Steer °",field:"steering",scale:1,min:-180,max:180},
    {label:"Gear",field:"gear",scale:1,min:-1,max:8}
  ] as const;
  const bounds=$derived.by(()=>{
    let delta=.25,speed=300,angle=90;
    if(a&&b)for(let i=0;i<a.points.length;i++){
      const x=a.points[i],y=b.points[i];
      delta=Math.max(delta,Math.abs(y.lapTime-x.lapTime));
      speed=Math.max(speed,x.speedKph,y.speedKph);
      angle=Math.max(angle,Math.abs(x.steering),Math.abs(y.steering));
    }
    return {delta,speed,angle};
  });
  function draw(el:HTMLCanvasElement,w:number,first:Lap,second:Lap,start:number,end:number,focus:number,range:typeof bounds){
    const dpr=Math.min(2,devicePixelRatio);
    if(el.width!==Math.round(w*dpr)||el.height!==height*dpr){
      el.width=Math.round(w*dpr);el.height=height*dpr;
    }
    const c=el.getContext("2d");
    if(!c)return;
    c.setTransform(dpr,0,0,dpr,0,0);
    c.clearRect(0,0,w,height);
    c.font="600 12px Inter, Segoe UI, sans-serif";
    const plot=w-margin-16,span=end-start,length=first.length;
    const x=(d:number)=>margin+plot*(d/length-start)/span;
    const from=Math.floor(start*length/5),to=Math.min(first.points.length-1,Math.ceil(end*length/5));
    const index=Math.min(to,Math.round(focus*length/5));
    const distance=first.points[index].distance;
    c.fillStyle=muted;
    for(let j=0;j<=5;j++){
      const pos=margin+plot*j/5;
      c.fillStyle="#202a39";c.fillRect(pos,24,1,450);
      c.fillStyle=muted;c.textAlign=j===5?"right":j===0?"left":"center";
      c.fillText(Math.round((start+span*j/5)*length)+" m",pos,15);
    }
    c.textAlign="left";
    traces.forEach(({label,field,scale,min,max},row)=>{
      const top=30+row*75;
      const limit=row===0?range.delta:row===1?range.speed:row===4?range.angle:max;
      const low=row===0||row===4?-limit:min;
      const y=(v:number)=>top+60-58*(v-low)/(limit-low);
      const value=(p:Point,i:number)=>row===0?p.lapTime-first.points[i].lapTime:p[field]*scale;
      c.fillStyle="#2a3648";c.fillRect(0,top+67,w,1);
      c.fillStyle=muted;c.fillText(label,6,top+13);
      c.save();c.beginPath();c.rect(margin,top,plot,64);c.clip();
      if(low<0){c.fillStyle="#475970";c.fillRect(margin,y(0),plot,1)}
      for(const lap of [first,second]){
        if(row===0&&lap===first)continue;
        c.beginPath();c.strokeStyle=lap===first?cyan:gold;c.lineWidth=1.6;
        if(lap===first)c.setLineDash([5,3]);else c.setLineDash([]);
        for(let i=from;i<=to;i++){
          const p=lap.points[i],px=x(p.distance);
          if(row===5&&i>from)c.lineTo(px,y(lap.points[i-1].gear));
          c.lineTo(px,y(value(p,i)));
        }
        c.stroke();
      }
      c.restore();
      const v=value(second.points[index],index);
      if(row===0){c.fillStyle=tone(v);c.fillText(signed(v),6,top+40)}
      else{
        c.fillStyle=cyan;c.fillText(String(Math.round(value(first.points[index],index))),6,top+33);
        c.fillStyle=gold;c.fillText(String(Math.round(v)),6,top+52);
      }
    });
    c.fillStyle="#e8f2ff";c.fillRect(Math.min(w-16,Math.max(margin,x(distance))),22,1,452);
  }
  $effect(()=>{
    if(!canvas||!width||!a||!b)return;
    const args=[canvas,width,a,b,left,right,cursor,bounds] as const;
    const frame=requestAnimationFrame(()=>draw(...args));
    return ()=>cancelAnimationFrame(frame);
  });
  function view(start:number,span:number){
    span=Math.max(.025,Math.min(1,span));
    left=Math.max(0,Math.min(1-span,start));right=left+span;
    cursor=Math.min(right,Math.max(left,cursor));
  }
  function zoom(factor:number){
    const span=Math.min(1,Math.max(.025,(right-left)*factor));
    view(cursor-(cursor-left)*span/(right-left),span);
  }
  function point(e:MouseEvent){
    const x=e.clientX-canvas!.getBoundingClientRect().left-margin;
    return Math.min(1,Math.max(0,x/(width-margin-16)));
  }
  function move(e:PointerEvent){
    if(grab?.pan)view(grab.start-(e.clientX-grab.x)*grab.span/(width-margin-16),grab.span);
    else cursor=left+point(e)*(right-left);
  }
  function down(e:PointerEvent){
    canvas!.setPointerCapture(e.pointerId);
    grab={x:e.clientX,start:left,span:right-left,pan:e.shiftKey||e.button===1};
    move(e);
  }
  function wheel(e:WheelEvent){
    e.preventDefault();cursor=left+point(e)*(right-left);
    zoom(e.deltaY>0?1.3:1/1.3);
  }
  function choose(isReference:boolean,n:number){
    if(isReference){if(n===cmp)cmp=ref;ref=n}
    else{if(n===ref)ref=cmp;cmp=n}
  }
</script>
{#if a&&b}
  <section class="analysis">
    <div class="heading"><h3>{a.track} · {a.car} {a.class}</h3><span>{tape.active?"Replay":mock?"Demo":"Session"} · {a.length} m</span></div>
    <div class="pair">
      {#each ["Reference Lap","Comparison Lap"] as label,i}
        <label style:color={i?gold:cyan}>{label}
          <select value={i?cmp:ref} onchange={e=>choose(!i,+e.currentTarget.value)}>
            {#each laps as option,j}
              <option value={j}>L{option.number} · {stamp(option.total)} · {option.valid?"Valid":"Invalid"} · {option.source}</option>
            {/each}
          </select>
        </label>
      {/each}
    </div>
    <div class="splits">
      {#each ["S1","S2","S3","Lap"] as name,i}
        {@const base=i===3?a.total:a.sectors[i]}
        {@const other=i===3?b.total:b.sectors[i]}
        {@const diff=base!=null&&other!=null?other-base:null}
        <span>{name} <b style:color={tone(diff??0)}>{signed(diff)}</b></span>
      {/each}
    </div>
    <div class="controls">
      <b>{Math.min(a.length,Math.round(cursor*a.length/5)*5)} m</b>
      <span>Wheel to zoom · Shift + drag to pan</span>
      <button onclick={()=>zoom(.5)}>Zoom in</button><button onclick={()=>zoom(2)}>Zoom out</button><button onclick={reset}>Reset view</button>
    </div>
    <canvas bind:this={canvas} bind:clientWidth={width} aria-label="Lap traces by distance" onwheel={wheel} onpointerdown={down} onpointermove={move} onlostpointercapture={()=>grab=null}></canvas>
    <h3>Largest time changes · 250 m</h3>
    <div class="changes">
      {#each changes as change}
        <button onclick={()=>{cursor=(change.start+125)/a.length;view(cursor-250/a.length,500/a.length)}}>
          <b>{change.start}–{change.end} m</b>
          <strong style:color={tone(change.change)}>{signed(change.change)} s</strong>
          <span>Min speed {change.speed>0?"+":""}{change.speed} km/h</span>
          <span>Braking {change.brake==null?"—":change.brake===0?"at same point":Math.abs(change.brake)+" m "+(change.brake<0?"earlier":"later")}</span>
        </button>
      {/each}
    </div>
  </section>
{:else}
  <section class="box"><h3>{laps.length} / 2 laps available</h3><p>{error||"Complete two timed laps or enable Demo Mode to compare Monza traces."}</p></section>
{/if}
<style>
  .analysis{max-width:1260px;color:#e4eefa}
  .pair,.changes{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px}
  .analysis .pair label{display:flex;flex-direction:column;align-items:stretch;min-width:0;font-size:13px}
  .analysis .pair select{width:100%;max-width:none;padding:10px}
  .splits,.controls{display:flex;align-items:center;gap:12px;flex-wrap:wrap;font-size:13px;color:#a3b2c8}
  .splits{background:#141d2a;padding:12px;justify-content:space-around}
  .splits b{margin-left:8px;font-size:17px}
  .controls{margin:12px 0}.controls span{margin-right:auto}.controls b{color:white;min-width:60px}
  canvas{display:block;width:100%;height:486px;padding:0;background:#101620;cursor:crosshair;touch-action:none}
  h3{margin:14px 0}.changes{grid-template-columns:repeat(3,minmax(0,1fr))}
  .changes button{display:grid;justify-content:start;text-align:left;font-size:13px}.changes strong{font-size:20px}
</style>
