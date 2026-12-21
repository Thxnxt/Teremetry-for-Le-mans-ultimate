<script lang="ts">
  import {books,config,saveTyres} from "../lib/tyres.svelte";
  import {analyse,decide,target,compound,type Summary} from "../lib/tyres";
  import {pit,savePit,outlook} from "../lib/pit.svelte";
  import {tape} from "../lib/replay.svelte";
  import {stamp} from "../lib/laps";
  import {layout} from "../lib/layout.svelte";
  let {mock}:{mock:boolean}=$props();
  const list=$derived(tape.active?books.replay:mock?books.demo:books.live);
  let selected=$state(-1);
  const index=$derived(selected>=0&&selected<list.length?selected:list.length-1);
  const summaries=$derived(list.map(s=>analyse(s,config)));
  const view=$derived(summaries[index]);
  const fmt=(v?:number|null,n=2)=>v!=null&&Number.isFinite(v)?v.toFixed(n):"N/A";
  const signed=(v?:number|null)=>v==null?"N/A":(v>0?"+":"")+fmt(v);
  const lap=(v:number|null)=>v==null?"N/A":stamp(v);
  let sequential=$state(false);
  let fill=$state(30);
  let ready=false;
  $effect(()=>{
    if(!ready){
      sequential=pit.sequential;
      fill=outlook.data?.fill??pit.litres;
      ready=true;
    }
  });
  const choice=$derived(decide(view,{...pit,sequential},fill,config.horizon));
  const palette=["#49dcff","#ffb855","#52e5a5","#f688b8"];
  const fields=[["warning","Warning · %",1],["cliff","Cliff · %",1],["effect","Fuel effect · s/kg",.001],["density","Density · kg/L",.01],["low","Min · °C",1],["high","Max · °C",1]] as const;
  function update(){queueMicrotask(saveTyres)}
  function metric(s:Summary,channels:number[]){
    const stats=s.tyres.flatMap(w=>channels.map(i=>w.stats[i])).filter(x=>x.avg!=null);
    if(!stats.length)return "N/A";
    return fmt(stats.reduce((sum,x)=>sum+x.avg!,0)/stats.length,1)+" / "+fmt(Math.max(...stats.map(x=>x.max!)),1);
  }
  function axle(s:Summary,i:number){
    const a=s.tyres[i].rate,b=s.tyres[i+1].rate;
    return a!=null&&b!=null?(a+b)/2:null;
  }
  function group(s:Summary,i:number,j:number,count=1){
    const stats=s.tyres[i].stats.slice(j,j+count);
    if(stats.every(v=>v.avg==null))return "N/A";
    return stats.map(v=>fmt(v.avg,1)).join(" · ")+" / "+stats.map(v=>fmt(v.max,1)).join(" · ");
  }
  let canvas=$state<HTMLCanvasElement>();
  let width=$state(0);
  let wear=$state(false);
  $effect(()=>{
    const ctx=canvas?.getContext("2d");
    if(!ctx||!canvas||!view||width<1)return;
    const dpr=window.devicePixelRatio;
    canvas.width=width*dpr;canvas.height=280*dpr;
    ctx.scale(dpr,dpr);
    ctx.font="11px Inter, sans-serif";
    const rows=view.rows;
    const x=(i:number)=>62+(width-88)*i/Math.max(1,rows.length-1);
    function graph(top:number,series:(number|null)[][],colors:string[],unit:string){
      const values=series.flat().filter((v):v is number=>v!=null);
      if(!values.length)return;
      const min=Math.min(...values)-.1, max=Math.max(...values)+.1;
      const y=(v:number)=>top+94*(max-v)/(max-min);
      for(let i=0;i<3;i++){
        const v=min+(max-min)*i/2;
        ctx!.fillStyle="#9bb0c6";ctx!.fillText(fmt(v,1)+unit,0,y(v)+4);
        ctx!.strokeStyle="#283746";ctx!.beginPath();ctx!.moveTo(58,y(v));ctx!.lineTo(width-14,y(v));ctx!.stroke();
      }
      series.forEach((line,j)=>{
        ctx!.lineWidth=1.8;ctx!.strokeStyle=colors[j];ctx!.fillStyle=colors[j];
        ctx!.beginPath();
        line.forEach((v,i)=>{
          if(v==null)return;
          if(line[i-1]!=null)ctx!.lineTo(x(i),y(v));else ctx!.moveTo(x(i),y(v));
          ctx!.fillRect(x(i)-2,y(v)-2,4,4);
        });
        ctx!.stroke();
      });
    }
    graph(12,palette.map((_,i)=>rows.map(r=>r.end[i]==null?null:wear?100-r.end[i]!:r.end[i])),palette,"%");
    graph(150,[rows.map(r=>r.time),rows.map(r=>r.pace)],["#899ab5","#49dcff"],"s");
    rows.forEach((r,i)=>{
      if(i%Math.max(1,Math.ceil(rows.length*45/width))===0){
        ctx.fillStyle="#b8c9de";ctx.fillText("L"+r.lap,x(i)-6,266);
      }
    });
  });
</script>
<div class="tyre-page">
  <div class="bar">
    <b>{tape.active?"REPLAY MODE":mock?"DEMO · Monza · Mercedes-AMG LMGT3 · 2 stints":"LMU Live"}</b>
    <label>Overlay<select bind:value={pit.extended} onchange={()=>queueMicrotask(savePit)}><option value={false}>Compact</option><option value={true}>Extended</option></select></label>
  </div>
  {#if !layout.tyres.visible&&!mock&&!tape.active}<p>Tracking paused · enable Tyre & Brake Temps in Overlays</p>{/if}
  {#if view}
    <section>
      <div class="bar">
        <h3>Tyre life & pace</h3>
        <select aria-label="Stint" bind:value={selected}><option value={-1}>Latest stint</option>
          {#each list as _,i}<option value={i}>Stint {i+1}</option>{/each}
        </select>
        <button onclick={()=>wear=!wear}>{wear?"Show life":"Show wear"}</button>
      </div>
      <p>Stint {index+1} · {view.compound} · {view.rows.length} clean laps · observed age {fmt(view.age,1)} laps · {signed(view.slope)} s/lap</p>
      <div class="bar">
        {#each view.tyres as w,i}<b style:color={palette[i]}>{w.name} {fmt(w.remaining,1)}%</b>{/each}
        <span>Front {fmt(axle(view,0))} / Rear {fmt(axle(view,2))} %/lap</span>
      </div>
      {#if view.rows.length}
        <div bind:clientWidth={width}><canvas bind:this={canvas}></canvas></div>
        <p>{wear?"Wear":"Life"} by wheel · Grey actual pace / <b>Cyan fuel-corrected</b></p>
      {:else}<p>Waiting for a complete clean lap</p>{/if}
    </section>
    <section>
      <div class="bar"><h3>Next stint</h3><strong>{choice.call}</strong>
        <b>{signed(choice.net)} s</b></div>
      <div class="bar">
        <label>Service rule<select bind:value={sequential}><option value={false}>Simul.</option><option value={true}>Seq.</option></select></label>
        <label>Fill · L<input type="number" min="0" bind:value={fill}/></label>
        <label>Next laps<input type="number" min="1" max="100" bind:value={config.horizon} onchange={update}/></label>
      </div>
      <p>Four tyres · pit cost {fmt(choice.cost)} s · estimated track gain {fmt(choice.gain)} s · + favors change {choice.critical?"· Cliff or puncture override":""}</p>
      <p>Limiting tyre <b>{view.limit?.name??"N/A"}</b> · assumed wear 1.0 = new · Flatspot: N/A</p>
      <table><thead><tr><th>Wheel</th><th>Compound</th><th>Life</th><th>%/lap</th><th>To warning</th><th>To cliff</th></tr></thead>
        <tbody>{#each view.tyres as w}
          <tr><th>{w.name} {w.wheel.flat?"Puncture / Flat":""}</th><td>{compound(w.wheel)}</td><td>{fmt(w.remaining,1)}%</td><td>{fmt(w.rate)}</td><td>{fmt(w.warn,1)} laps</td><td>{fmt(w.cliff,1)} laps</td></tr>
        {/each}</tbody>
      </table>
    </section>
    <section>
      <h3>Stint comparison</h3>
      <p>Clean lap times · temperature average / peak °C</p>
      <table><thead><tr><th>Stint</th><th>Compound</th><th>Clean</th><th>Actual</th><th>Corrected</th><th>s/lap</th><th>Surface</th><th>Carcass</th><th>Inner</th><th>%/lap F / R</th></tr></thead>
      <tbody>{#each summaries as s,i}
        <tr class:active={i===index}><th>{i+1}</th><td>{s.compound}</td><td>{s.rows.length}</td><td>{lap(s.avg)}</td><td>{lap(s.pace)}</td><td>{signed(s.slope)}</td><td>{metric(s,[0,1,2])}</td><td>{metric(s,[3])}</td><td>{metric(s,[4,5,6])}</td><td>{fmt(axle(s,0))} / {fmt(axle(s,2))}</td></tr>
      {/each}</tbody></table>
    </section>
    <section>
      <h3>Thermal · average / peak</h3>
      <p>Surface and inner layer · I / M / O in °C · positive centre spread means a hotter middle</p>
      {#each view.tyres as w,i}
        {@const band=target(w.wheel,config)}
        {@const average=w.stats[1].avg}
        <div class="thermal">
          <b>{w.name}{#if (w.stats[8].avg??0)<-8} · outer hot{/if}</b>
          <div>Surface {group(view,i,0,3)}<br/>Inner {group(view,i,4,3)}</div>
          <div>Carcass {group(view,i,3)} °C<br/>Pressure {group(view,i,7)} kPa</div>
          <div>I − O {fmt(w.stats[8].avg,1)} °C<br/>M − Avg(I,O) {fmt(w.stats[9].avg,1)} °C</div>
          <div>{band.assumed?"Assumed default":tape.active?"Recorded":mock?"Demo":"Live Data"} · {fmt(band.low,0)}–{fmt(band.high,0)} °C<br/>
            <strong>{average==null?"N/A":average<band.low?"Cold":average>band.high?"Hot":"In range"}</strong> · middle</div>
        </div>
      {/each}
    </section>
  {:else}<p>Waiting for tyre data · enable Demo Mode to inspect two stints.</p>{/if}
  <section>
    <h3>Model settings · Assumed</h3>
    <div class="bar">{#each fields as [key,label,step]}
      <label>{label}<input type="number" min="0" {step} bind:value={config[key]} onchange={update}/></label>
    {/each}</div>
    <p>Warning and cliff use remaining life. Thermal targets use ±5 °C when available.</p>
  </section>
</div>
<style>
  .tyre-page{font-size:13px;font-variant-numeric:tabular-nums}
  section{padding:16px;margin:14px 0;border-radius:10px;background:#131822;border:var(--border);overflow:auto}
  .bar,.thermal{display:flex;align-items:center;gap:12px;justify-content:space-between;flex-wrap:wrap}
  .thermal{border-top:var(--border);padding:11px 0;line-height:1.8;font-size:12px}
  p{margin:12px 0;color:#a7b9cf}
  canvas{display:block;width:100%;height:280px}
  table{width:100%;white-space:nowrap;text-align:right;font-size:12px;border-collapse:collapse}
  th,td{padding:9px 7px;border-top:var(--border)}
  th:first-child{text-align:left}
  .tyre-page input{width:78px}
  .tyre-page label{border:0}
  b,.active{color:var(--cyan)}
  strong{color:#ffbf62}
</style>
