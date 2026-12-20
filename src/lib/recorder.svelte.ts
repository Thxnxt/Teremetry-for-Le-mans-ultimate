import {invoke} from "@tauri-apps/api/core";
import {listen,emitTo} from "@tauri-apps/api/event";
import type {UiState} from "./types";
import {Profile,probe,setProbe,type Capture,type NativeRow} from "./profiler";
import {reportFor,type Scenario,type Manual,type Csv} from "./report";
import meta from "../../package.json";

export const debug=$state({
  phase:"",progress:0,delay:5,seconds:60,hotkey:true,saving:false,message:"",
  scenario:{label:"Test 60Hz",car:"",track:"",weather:"",notes:""} as Scenario,
  manual:{} as Manual,csv:null as Csv|null
});
let last=$state.raw<Capture|null>(null);
let prior=$state.raw<Capture|null>(null);
let stem="";
let priorLabel="";
let label="";
export function latest(){return last}
export function previous(){return {run:prior,label:priorLabel}}
export function clear(){
  prior=last=null;
  debug.manual={};debug.csv=null;debug.message="Cleared in memory. Saved files kept.";
}
function output(){
  if(!last)throw Error("No capture");
  return reportFor(last,meta.version,{...debug.scenario,label},debug.manual,debug.csv);
}
export async function save(){
  debug.saving=true;
  try{
    const {report,markdown}=output();
    const path=await invoke<string>("save_report",{stem,report:JSON.stringify(report,null,2),markdown});
    debug.message="Saved "+path+" (.json + .md)";
  }catch(e){debug.message="Export failed · "+String(e)}
  finally{debug.saving=false}
}
export async function copy(){
  try{
    await navigator.clipboard.writeText(output().markdown);
    debug.message="Markdown copied";
  }catch(e){debug.message="Copy failed · "+String(e)}
}
export async function toggle(){
  if(debug.saving || ["Starting","Stopping"].includes(debug.phase))return;
  const start=!debug.phase;
  const old=debug.phase;
  debug.phase=start?"Starting":"Stopping";
  if(start){debug.progress=0;debug.message=""}
  try{
    await invoke("record",{start,delay:debug.delay,seconds:debug.seconds});
  }catch(e){debug.phase=old;debug.message=String(e)}
}
export function attachRecorder(launcher:boolean,ui:()=>UiState){
  const listeners=[
    listen<number>("debug-countdown",e=>{debug.phase="Ready";debug.progress=e.payload}),
    listen<Record<string,unknown>>("debug-begin",e=>{
      debug.phase="REC";debug.progress=0;
      if(launcher && last){debug.csv=null;debug.manual={}}
      if(!launcher)setProbe(new Profile(e.payload,ui()));
    }),
    listen("debug-cancel",()=>{debug.phase="";setProbe();debug.message="Cancelled"})
  ];
  if(launcher){
    invoke<{hotkey:boolean}>("debug_status").then(s=>debug.hotkey=s.hotkey).catch(()=>debug.hotkey=false);
    listeners.push(
      listen("debug-toggle",()=>void toggle()),
      listen<number>("debug-progress",e=>debug.progress=Math.round(e.payload)),
      listen<Capture>("debug-complete",async e=>{
        prior=last;priorLabel=label;
        last=e.payload;
        label=debug.scenario.label.trim()||"Run";
        stem="teremety-debug-"+last.started.replace(/[^0-9]/g,"")+"-"+label.replace(/[^a-zA-Z0-9_-]+/g,"-").slice(0,44);
        debug.phase="";
        debug.progress=Math.round(last.summary.seconds);
        await save();
      })
    );
  }else{
    listeners.push(
      listen<NativeRow>("debug-sample",e=>{
        probe?.sample(e.payload,ui());
        debug.progress=Math.round(e.payload.t);
      }),
      listen<NativeRow>("debug-final",async e=>{
        debug.phase="";
        if(!probe)return;
        probe.sample(e.payload,ui());
        const result=probe.finish();
        setProbe();
        await emitTo("launcher","debug-complete",result);
      })
    );
  }
  return ()=>{setProbe();for(const p of listeners)void p.then(f=>f())};
}
