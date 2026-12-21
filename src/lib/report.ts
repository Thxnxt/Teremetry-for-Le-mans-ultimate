import type {Capture,Metric} from "./profiler";
import type {parsePresentMon} from "./presentmon";
export type Csv=ReturnType<typeof parsePresentMon>;
export type Scenario={label:string;track:string;car:string;ai?:number;weather:string;notes:string};
export type Manual={averageFps?:number;low1?:number;gpuPct?:number};

export function fmt(x:Metric|undefined){
  if(typeof x!=="number")return x??"N/A";
  if(!Number.isFinite(x))return "N/A";
  if(Number.isInteger(x))return String(x);
  return x>0 && x<0.01 ? x.toPrecision(3) : x.toFixed(2);
}
const clean=(s:string)=>s.replace(/[|\r\n<>]/g," ");
export function reportFor(run:Capture,version:string,scenario:Scenario,manual:Manual,csv:Csv|null){
  const {summary:s,rows,initial,env}=run;
  type Row=typeof rows[number];
  const mean=(fn:(row:Row)=>Metric)=>{
    let total=0,seconds=0,missing="N/A (no valid samples)";
    for(const r of rows){
      const v=fn(r);
      if(typeof v==="number"){total+=v*r.dt;seconds+=r.dt}
      else if(typeof v==="string")missing=v;
    }
    return seconds?total/seconds:missing;
  };
  function processCpu(key:"app"|"webview"){
    const avg=mean(r=>r.system[key].cpuPct);
    if(avg===0 && rows.some(r=>(r.system[key].cycles??0)>0))return "N/A (CPU time below counter resolution, cycles observed)";
    return avg;
  }
  const measured={
    systemCpuPct:mean(r=>r.system.systemCpuPct),ramUsedMiB:mean(r=>r.system.ramUsedMiB),
    appCpuPct:processCpu("app"),appRssMiB:mean(r=>r.system.app.rssMiB),
    webviewCpuPct:processCpu("webview"),webviewRssMiB:mean(r=>r.system.webview.rssMiB),
    gpuBusiestEnginePct:mean(r=>r.system.gpuBusiestEnginePct),
    jsHeapStartMiB:rows[0].heapMiB,jsHeapEndMiB:rows[rows.length-1].heapMiB
  };
  const c=s.counters;
  const game={presentMon:csv??"N/A (not imported)",manual:{averageFps:manual.averageFps??null,low1:manual.low1??null,gpuPct:manual.gpuPct??null}};
  const rates={sharedMemoryHz:c.sharedCopies/s.seconds,inputsHudHz:c.inputsHud/s.seconds,raceHudHz:c.raceHud/s.seconds,
    inputsLauncherHz:c.inputsLauncher/s.seconds,raceLauncherHz:c.raceLauncher/s.seconds};
  const report={schema:1,version,scenario,game,measured,rates,...run,units:"CPU % of system capacity. RAM and heap in MiB. Histogram bins 0.1 ms. null = unavailable. HUD Hz includes hidden time."};
  const states=[...new Set(rows.map(r=>r.link||"Unknown"))].join(", ");
  const lines=[
    "# Teremety performance report — "+clean(scenario.label),"",
    run.started+" · v"+version+" · "+initial.mode+" · "+initial.refresh+" Hz · "+fmt(s.seconds)+" s",
    "", "## Scenario (user supplied)",
    [scenario.track,scenario.car,scenario.ai==null?"":"AI "+scenario.ai,scenario.weather].filter(Boolean).map(clean).join(" / ")||"N/A",
    "",clean(scenario.notes)||"No notes","",
    "## Environment (measured)",
    [env.os,env.cpu,env.logicalCores+" logical cores",env.ramMiB+" MiB RAM",env.primaryGpu,JSON.stringify(env.primaryDisplay)].join(" · "),
    "", "HUD at start "+(initial.hud?"visible":"hidden")+" · "+Object.entries(initial.overlays).map(([k,v])=>k+" "+(v?"on":"off")).join(", "),
    "", "LMU_Data · "+states+" · "+rows.length+" samples · HUD visible for "+fmt(rows.reduce((a,r)=>a+(r.hud?r.dt:0),0))+" s",
    "", "## HUD and system (measured)", "", "| Metric | Value |","|---|---:|"
  ];
  function row(name:string,...values:(Metric|undefined)[]){lines.push("| "+name+" | "+values.map(fmt).join(" / ")+" |")}
  row("HUD Canvas updates / Hz",s.draws,s.averageHz);
  row("Interval median / P95 / P99 / max (ms)",s.medianMs,s.p95Ms,s.p99Ms,s.maxMs);
  row("Spikes ≥20 / ≥33 / ≥50 ms",s.spikes20,s.spikes33,s.spikes50);
  row("Hidden / disabled sampled seconds",rows.reduce((n,r)=>n+(r.hud?0:r.dt),0),rows.reduce((n,r)=>n+(r.config.overlays.inputs?0:r.dt),0));
  row("Draws while HUD hidden / Inputs disabled",s.hiddenDraws,s.disabledDraws);
  row("Dropped intervals",s.droppedIntervals);
  row("Canvas avg / max (ms)",s.canvasAvgMs,s.canvasMaxMs);
  row("Inputs callback / long tasks (ms/s)",s.callbackMsPerSec,s.longTaskMsPerSec);
  row("JS heap start / end (MiB)",measured.jsHeapStartMiB,measured.jsHeapEndMiB);
  row("System CPU % / RAM used / total MiB",measured.systemCpuPct,measured.ramUsedMiB,Number(env.ramMiB)||null);
  row("Teremety CPU % / working set MiB",measured.appCpuPct,measured.appRssMiB);
  row("WebView2 children CPU % / working set MiB",measured.webviewCpuPct,measured.webviewRssMiB);
  row("Measured CPU cycles (millions) · app / WebView2",...(["app","webview"] as const).map(key=>rows.some(r=>r.system[key].cycles!=null)?rows.reduce((n,r)=>n+(r.system[key].cycles??0),0)/1e6:null));
  row("GPU busiest engine % (system)",measured.gpuBusiestEnginePct);
  row("Shared memory copies/s / read failures / stale reads",rates.sharedMemoryHz,c.readFailures,c.staleReads);
  row("HUD Inputs / Race IPC Hz",rates.inputsHudHz,rates.raceHudHz);
  row("Launcher Inputs / Race IPC Hz",rates.inputsLauncherHz,rates.raceLauncherHz);
  row("IPC errors",c.ipcErrors);
  row("Recorder estimate (ms/sample)",s.profilerMsPerSample);
  lines.push("","## Game metrics (external sources)","","| Source | Average FPS | 1% low | 0.1% low | P95 ms | P99 ms | GPU % |","|---|---:|---:|---:|---:|---:|---:|",
    "| PresentMon CSV | "+[csv?.averageFps,csv?.low1,csv?.low01,csv?.p95Ms,csv?.p99Ms,null].map(fmt).join(" | ")+" |",
    "| Manual | "+[manual.averageFps,manual.low1,null,null,null,manual.gpuPct].map(fmt).join(" | ")+" |","",
    csv?clean(csv.stream)+" · "+csv.column+" · "+csv.frames+" valid frames · "+csv.rejected+" rejected · "+csv.warning:"No CSV imported.",
    "", "HUD Hz includes hidden time. Intervals exclude pauses between mounts. Spike thresholds overlap. At 30 Hz, ≥33 ms is expected.",
    "CPU uses total capacity. Means use valid samples. Working sets can include shared pages. GPU is the busiest engine across processes.",
    "Callback time estimates only the Inputs draw callback. Long tasks may overlap. Recorder time includes native sampling and JS bookkeeping, excluding transport and export.",
    "CSV covers the entire supplied capture. Lows use 1000 divided by the mean of the slowest fraction of frames. N/A means unavailable.");
  return {report,markdown:lines.join("\n")+"\n"};
}
