import {layout,settings} from "./layout.svelte";
import {catalog} from "./catalog";
import type {UiState} from "./types";
export type Metric=number|string|null;
type ProcessSample={cycles:number|null;cpuTime100ns:number|null;cpuPct:Metric;rssMiB:Metric;count:number;expected:number};
export interface NativeRow{
  t:number;dt:number;link:string;hud:boolean;counts:Record<string,number>;nativeMs:number;
  system:{systemCpuPct:Metric;ramUsedMiB:Metric;ramTotalMiB:Metric;app:ProcessSample;webview:ProcessSample;gpuBusiestEnginePct:Metric};
}
export function config(ui:UiState){
  return {mode:ui.mock?"Demo Mode":"LMU Live",hud:!!ui.hud,refresh:settings.refresh,
    overlays:Object.fromEntries(catalog.map(({id})=>[id,layout[id].visible]))};
}

export class Profile {
  readonly started=new Date().toISOString();
  readonly initial;
  readonly histogram:Record<number,number>={};
  readonly rows:ReturnType<Profile["collect"]>[]=[];
  private observer?:PerformanceObserver;
  private ring=new Float64Array(512);
  private pos=0;
  private previous=0;
  private draws=0;
  private hidden=0;
  private disabled=0;
  private canvas=0;
  private maxCanvas=0;
  private callback=0;
  private longMs=0;
  private probeMs=0;
  private hud:boolean;
  constructor(public env:Record<string,unknown>,ui:UiState){
    this.initial=config(ui);
    this.hud=!!ui.hud;
    if(PerformanceObserver.supportedEntryTypes.includes("longtask")){
      this.observer=new PerformanceObserver(list=>{for(const e of list.getEntries())this.longMs+=e.duration});
      this.observer.observe({type:"longtask"});
    }
  }
  visibility(hud:boolean){this.hud=hud;if(!hud)this.previous=0}
  pause(){this.previous=0}
  draw(start:number,canvasStart:number){
    const end=performance.now();
    const elapsed=end-canvasStart;
    this.canvas+=elapsed;
    this.maxCanvas=Math.max(this.maxCanvas,elapsed);
    this.callback+=end-start;
    if(this.previous)this.ring[this.pos++%this.ring.length]=start-this.previous;
    this.previous=start;
    this.draws++;
    if(!this.hud)this.hidden++;
    if(!layout.inputs.visible)this.disabled++;
    this.probeMs+=performance.now()-end;
  }
  private collect(row:NativeRow,ui:UiState){
    const begin=performance.now();
    let max=0,s20=0,s33=0,s50=0;
    const count=Math.min(this.pos,this.ring.length);
    for(let i=0;i<count;i++){
      const ms=this.ring[i], bin=Math.round(ms*10);
      this.histogram[bin]=(this.histogram[bin]??0)+1;
      max=Math.max(ms,max);
      if(ms>=20)s20++;
      if(ms>=33)s33++;
      if(ms>=50)s50++;
    }
    if(this.observer)for(const e of this.observer.takeRecords())this.longMs+=e.duration;
    const memory=(performance as Performance & {memory?:{usedJSHeapSize:number}}).memory;
    const data={...row,config:config(ui),draws:this.draws,hiddenDraws:this.hidden,disabledDraws:this.disabled,
      hz:this.draws/row.dt,spikes20:s20,spikes33:s33,spikes50:s50,maxMs:max||null,
      droppedIntervals:this.pos-count,canvasMs:this.canvas,canvasMaxMs:this.maxCanvas,callbackMs:this.callback,
      longTaskMs:this.observer?this.longMs:null,heapMiB:memory?memory.usedJSHeapSize/1048576:null,
      profilerJsMs:0};
    this.pos=this.draws=this.hidden=this.disabled=this.canvas=this.maxCanvas=this.callback=this.longMs=0;
    data.profilerJsMs=this.probeMs+performance.now()-begin;
    this.probeMs=0;
    return data;
  }
  sample(row:NativeRow,ui:UiState){this.rows.push(this.collect(row,ui))}
  close(){this.observer?.disconnect()}
  finish(){
    this.close();
    const {initial,env,started,rows,histogram}=this;
    const seconds=rows[rows.length-1].t;
    const sum=(fn:(r:typeof rows[number])=>number)=>rows.reduce((a,r)=>a+fn(r),0);
    const peak=(fn:(r:typeof rows[number])=>number)=>rows.reduce((a,r)=>Math.max(a,fn(r)),0);
    const bins=Object.keys(histogram).map(Number).sort((a,b)=>a-b);
    const count=bins.reduce((n,k)=>n+histogram[k],0);
    function quantile(q:number){
      let rank=Math.ceil(count*q);
      for(const k of bins)if((rank-=histogram[k])<=0)return k/10;
      return null;
    }
    const draws=sum(r=>r.draws);
    const summary={seconds,draws,averageHz:draws/seconds,medianMs:quantile(.5),p95Ms:quantile(.95),p99Ms:quantile(.99),
      maxMs:peak(r=>r.maxMs??0)||null,spikes20:sum(r=>r.spikes20),spikes33:sum(r=>r.spikes33),spikes50:sum(r=>r.spikes50),
      hiddenDraws:sum(r=>r.hiddenDraws),disabledDraws:sum(r=>r.disabledDraws),droppedIntervals:sum(r=>r.droppedIntervals),
      callbackMsPerSec:sum(r=>r.callbackMs)/seconds,longTaskMsPerSec:this.observer?sum(r=>r.longTaskMs??0)/seconds:null,
      canvasAvgMs:draws?sum(r=>r.canvasMs)/draws:null,canvasMaxMs:draws?peak(r=>r.canvasMaxMs):null,
      profilerMsPerSample:sum(r=>r.nativeMs+r.profilerJsMs)/rows.length,
      counters:Object.fromEntries(Object.keys(rows[0].counts).map(k=>[k,sum(r=>r.counts[k])]))};
    return {started,env,initial,summary,histogramTenthsMs:histogram,rows};
  }
}
export type Capture=ReturnType<Profile["finish"]>;
export let probe:Profile|undefined;
export function setProbe(p?:Profile){probe?.close();probe=p}
