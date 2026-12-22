<script lang="ts">
  import {config,saveTyres,measuredDeg} from "../lib/tyres.svelte";
  import {measured,outlook,pit,savePit,trackKey,laneDefault} from "../lib/pit.svelte";
  import {defaults} from "../lib/strategy";
  import {settings,save} from "../lib/layout.svelte";
  import {time} from "../lib/race";
  let {mock}:{mock:boolean}=$props();
  const d=$derived(outlook.data);
  const p=$derived(d?.plan);
  const b=$derived(d?.battle);
  const fmt=(v:number|null|undefined,n=1)=>v!=null&&Number.isFinite(v)?v.toFixed(n):"—";
  const sign=(v:number)=>v>0?"+"+fmt(v):fmt(v);
  const pct=(line:number)=>100*line/(d?.end||1)+"%";
  const fields=[
    ["rate","Refuel · L/s"],["tyreSeconds","Four tyres · s"],["buffer","Repair / driver · s"],
    ["litres","Manual fill · L"]
  ] as const;
  const assumptions=[["gain","Fresh gain · s/lap"],["deg","Old tyre deg · s/lap"],["warmup","Cold out-lap · s"],["targetLoss","Rival stop · s"]] as const;
  function reset(){
    if(d) delete pit.losses[trackKey(d.r)];
    Object.assign(pit,defaults,{scenario:pit.scenario});
    config.measured=false;saveTyres();
    settings.reserve=1;
    save();savePit();
  }
  function store(){queueMicrotask(savePit)}
</script>
<div class="strategy">
  <div class="toolbar">
    {#if mock}
      <button class:chosen={pit.scenario==="A"} onclick={()=>{pit.scenario="A";savePit()}}>A · Undercut & traffic</button>
      <button class:chosen={pit.scenario==="B"} onclick={()=>{pit.scenario="B";savePit()}}>B · Fuel critical</button>
    {/if}
    <label>Fuel & pit HUD <select bind:value={pit.extended} onchange={store}><option value={false}>Compact</option><option value={true}>Extended</option></select></label>
  </div>
  {#if d}
    <section class="summary">
      <div class="top"><span>{mock?"DEMO":"LIVE DATA"} / {d.r.track} · L{d.r.lap} · {d.r.remaining==null?"Lap race":time(d.r.remaining)+" left"} · {d.r.flag}{#if d.r.remaining!=null} · {d.clock.source}{/if}</span>
        <strong>{d.call}</strong></div>
      <div class="metrics">
        <div>Fuel remaining<b>{fmt(d.f.litres)} L</b></div>
        <div>Stint range<b>{fmt(p?.range??d.f.lapsLeft)} laps</b></div>
        <div>Required<b>{fmt(p?.need)} L</b></div>
        <div>Next fill<b>{fmt(p?.next)} L</b></div>
        <div>Est. pit loss<b>{fmt(d.loss)} s</b></div>
      </div>
      {#if p && d.end && d.now!=null}
        <div class="top"><h3>{p.stops===0?"To finish":p.feasible?"Pit window":"Outside safe range"}</h3>
          <span>{#if p.recommended}L{p.earliest} → <em>BOX L{p.recommended}</em> → L{p.latest} · {/if} Finish L{d.end}</span></div>
        <div class="track">
          <i style:width={pct(d.now)}></i>
          {#if p.recommended}
            <i class="window" style:left={pct(p.earliest!-1)} style:width={pct(Math.min(d.end,p.latest)-p.earliest!+1)}></i>
          {/if}
          {#each p.stints as s}
            <i class="pin" style:left={pct(s.line)}></i>
          {/each}
        </div>
        <div class="top"><span>{fmt(p.laps,2)} laps left · {p.stints.length||"—"} stints</span><span>Est. tank empty L{Math.ceil(d.now+p.tank)} · +{time(d.pace?p.tank*d.pace:null)}</span></div>
        {#if p.stints.length}
          <div class="stints">
            {#each p.stints as s,i}
              <div>Stint {i+1} · <b>{s.line===d.end?"Finish":"Box"} L{s.line}</b><br/>{fmt(s.initial)} → {fmt(s.left)} L {s.fill?" · +"+fmt(s.fill)+" L":""}</div>
            {/each}
          </div>
        {/if}
      {:else}
        <p>{d.r.session<10?"Race plans are available in Race sessions.":"Waiting for clean laps, race limit and scoring."} Manual fill is used for pit estimates.</p>
      {/if}
    </section>
  {:else}
    <p>Waiting for LMU telemetry. Enable Demo Mode to try both strategies.</p>
  {/if}
  <div class="columns">
    <section>
      <h3>Fuel save</h3>
      <p>Session {fmt(d?.f.sessionBurn,2)} · Recent ≤3 clean {fmt(d?.f.perLap,2)} L/lap · {d?.f.cleanCount??0} clean</p>
      <label>Margin laps<select bind:value={settings.reserve} onchange={()=>queueMicrotask(save)}>{#each [0,.5,1,1.5,2] as value}<option {value}>{value}</option>{/each}</select></label>
      <label>Timed · leader +1 lap<input type="checkbox" bind:checked={pit.extra} onchange={store}/></label>
      <div class="line">Fuel left in tank <b>{fmt(d?.f.lapsLeft)} laps</b></div>
      <div class="line">Before margin <b>{p?sign(p.tank-p.laps):"—"} laps</b></div>
      <div class="line">Extend one lap <b>{p?.extend!=null?"−"+fmt(p.extend,2)+" L/lap":"N/A"}</b></div>
      <div class="line">Cut one stop <b>{p?.save!=null?"−"+fmt(p.save,2)+" L/lap":"N/A"}</b></div>
      <p>{p?.ve?"VE "+fmt(d?.f.energyPct)+"% · "+fmt(p.ve.left)+" laps · "+p.limited+" limited · assumes full VE after pit":"VE: N/A · Fuel-only"} · Pace {time(d?.pace??null)} {d?.f.cleanPace?"clean":"estimated"}</p>
    </section>
    <section>
      <h3>Rejoin now · estimated {d?.rejoin?.position?"P"+d.rejoin.position:"—"}</h3>
      <p>{d?.rejoin?.traffic?"TRAFFIC WARNING · ±3 s":"Projected traffic"} · {d?.rejoin?.complete?"Last / best pace":"Partial field"} · + ahead</p>
      <div class="ghost">
        {#each d?.rejoin?.ghosts??[] as car}
          {#if Math.abs(car.gap)<=10}<i class:cross={car.cross} style:left={50+car.gap*5+"%"} title={car.name+" "+sign(car.gap)}></i>{/if}
        {/each}
      </div>
      <div class="top"><span>−10 s</span><em>YOU</em><span>+10 s</span></div>
      {#each d?.rejoin?.ghosts.filter(c=>Math.abs(c.gap)<=10)??[] as car}
        <div class="line">{car.name} {car.cross?"· Other class":""}<b>{sign(car.gap)} s</b></div>
      {/each}
    </section>
    <section>
      <h3>Undercut simulator</h3>
      <label>Target<select bind:value={pit.target} onchange={store}>
        <option value={null}>Auto · P−1</option>
        {#each d?.choices??[] as c}<option value={c.id}>P{c.place} {c.name}</option>{/each}
      </select></label>
      {#if b}
        <p>{d?.target?.name} · {sign(b.gap)} s ahead · {fmt(b.rival)} s pace</p>
        <div class="line">Net / post-stop lead <b>+ favors you</b></div>
        <div class="line">Under <b>{sign(b.under)} / {sign(b.underLead)} s</b></div>
        <div class="line">Over <b>{sign(b.over)} / {sign(b.overLead)} s</b></div>
      {:else}<p>N/A · Need same-lap gaps and pace for both cars.</p>{/if}
      <p>Assumed · one lap, equal tyre model. Net = rival time − yours. Fresh pace includes cold penalty on exit.</p>
      <label>Use measured tyre deg<input type="checkbox" bind:checked={config.measured} onchange={()=>queueMicrotask(saveTyres)}/></label>
      <p>Tyre deg · {measuredDeg(mock)==null?"Assumed":"Measured"} {fmt(measuredDeg(mock)??pit.deg,3)} s/lap {mock?"· Demo":""}</p>
      {#each assumptions as [k,title]}
        <label>{title}<input type="number" min="0" step=".1" bind:value={pit[k]} onchange={store}/></label>
      {/each}
      <label>Target already pitted<input type="checkbox" bind:checked={pit.pitted} onchange={store}/></label>
    </section>
    <section>
      <div class="top"><h3>Pit settings</h3><button onclick={reset}>Reset defaults</button></div>
      <p>Assumed · {pit.sequential?"Seq.":"Simul."} · lane {fmt(d?.lane)} + service {fmt(d?.stop.stationary)} s</p>
      <label>Rule<select bind:value={pit.sequential} onchange={store}><option value={false}>Simultaneous</option><option value={true}>Sequential</option></select></label>
      <label>Tyres<select bind:value={pit.tyres} onchange={store}>{#each [0,2,4] as n}<option value={n}>{n}</option>{/each}</select></label>
      {#if d}
        {@const key=trackKey(d.r)}
        <label>Lane loss · s<input type="number" min="0" step=".1" value={pit.losses[key]??laneDefault(d.r.track)} onchange={e=>{const v=e.currentTarget.valueAsNumber;if(v>=0)pit.losses[key]=v;else delete pit.losses[key];savePit()}}/></label>
        {#if !mock}
          <p>Drive through the pits with HUD active after a clean lap. Check the estimate before applying.</p>
          <button disabled={!measured[key]} onclick={()=>{pit.losses[key]=measured[key]!;savePit()}}>Apply last lane estimate · {fmt(measured[key])} s</button>
        {/if}
      {/if}
      {#each fields as [k,title]}<label>{title}<input type="number" min={k==="rate"?.1:0} step=".1" bind:value={pit[k]} onchange={store}/></label>{/each}
      <p>Use Sequential when required by GTE or event rules. Two tyres use half the four-tyre time. Manual fill applies without a plan.</p>
    </section>
  </div>
</div>
<style>
  .strategy{font:13px var(--ui-font);font-variant-numeric:tabular-nums;color:#d7e2ef;max-width:1180px}
  .toolbar,.top,.line,.stints{display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap}
  .toolbar{justify-content:flex-start;margin:0 0 12px}
  .toolbar label{margin-left:auto;border:0}
  .columns{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(345px,100%),1fr));gap:14px}
  section{background:#131822;border:var(--border);padding:18px;border-radius:10px;min-width:0}
  .summary{margin-bottom:14px;background:linear-gradient(110deg,#122431,#131822 70%)}
  .metrics{display:grid;grid-template-columns:repeat(auto-fit,minmax(110px,1fr));gap:12px;color:#9cacbf;margin:20px 0}
  .metrics b{display:block;font-size:22px;color:white;margin-top:4px}
  strong,.cross{color:#ffc369}
  em,b{color:var(--cyan);font-style:normal}
  .line{padding:8px 0}
  p,.top span{color:#a6b7cb;line-height:1.55}
  p{margin:10px 0}
  .track,.ghost{position:relative;height:14px;background:#2e3b4e;margin:12px 0;border-radius:3px}
  i{position:absolute;background:#47728d;top:0;bottom:0;left:0}
  .pin,.ghost i{width:3px;top:-4px;bottom:-4px;background:var(--cyan)}
  .window,.ghost .cross{background:#f9ad47}
  .ghost{margin-top:26px;background:linear-gradient(90deg,#273547 35%,#46372b 35% 49.7%,white 49.7% 50.3%,#46372b 50.3% 65%,#273547 65%)}
  .stints{margin-top:12px;justify-content:flex-start;max-height:142px;overflow:auto}
  .stints div{border-left:2px solid #47dafa;padding-left:10px;line-height:1.6;flex:1;min-width:195px}
  .strategy input[type=number]{width:84px}
  .strategy select{max-width:160px}
</style>
