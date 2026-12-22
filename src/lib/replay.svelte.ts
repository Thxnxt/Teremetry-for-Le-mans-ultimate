import {History as TyreHistory} from "./tyres";
import {measuredDeg,replaySample,setReplay} from "./tyres.svelte";
import type {Tyre} from "./types";
import {invoke,isTauri} from "@tauri-apps/api/core";
import {listen} from "@tauri-apps/api/event";
import {demo,demoPoint} from "./demo";
import {settings} from "./layout.svelte";
import {pit,laneLoss} from "./pit.svelte";
import {compute,defaults,BattleFilter} from "./strategy";
import {markGarageReturn,reviewLegacy,AutoSession,traceLaps,sessionKey,Markers,mayStart,pack,locate,unpack,type Row,type Meta,type Key} from "./session";
import type {Message,Frame,Race} from "./types";
import type {Packet} from "./inputs.svelte";
import type {Lap} from "./laps";
import pkg from "../../package.json";

type Item={id:string;meta:Meta;duration:number;bytes:number;count:number;recovered:boolean};
export const desktop=isTauri();
export const tape=$state({active:false,recording:false,auto:localStorage.getItem("sessionAuto")==="yes",
  busy:false,message:"",elapsed:0,playing:false,speed:1,pos:0,id:"",loading:false});
let library=$state.raw<Item[]>([]);
let index=$state.raw<Key[]>([]);
let laps=$state.raw<Lap[]>([]);
let row=$state.raw<Row|null>(null);
let packet=$state.raw<Packet|null>(null);
let trace=$state.raw<number[][]>([]);
export const player={get trace(){return trace},get library(){return library},get index(){return index},get laps(){return laps},
  get row(){return row},get packet(){return packet}};
const cmd=<T=void>(op:string,id="",data:unknown=null)=>invoke<T>("sessions",{op,id,data});
export async function refresh(){
  if(desktop)library=(await cmd<Item[]>("list")).sort((a,b)=>b.id.localeCompare(a.id));
}
function meta(r:Race,mock:boolean,fixture=false):Meta{
  const car=r.entries.find(c=>c.id===r.driverId);
  return {schemaVersion:1,inputFormat:2,teremetyVersion:pkg.version,source:mock?"Demo":"LMU_Live",fixture,
    track:r.track,car:car?.car??"N/A",class:car?.class??"N/A",length:r.length,hz:fixture?30:settings.refresh,
    rule:!fixture&&pit.sequential?"Seq.":"Simul.",created:new Date().toISOString(),maxLaps:r.maxLaps,remaining:r.remaining};
}
function point(f:Frame|null):Packet{
  return f?[f.speedKmh,f.gear,f.throttle,f.brake,f.clutch,f.steeringDeg,f.absActive,f.tcActive]:[0,0,0,0,null,0,false,false];
}
class Capture{
  markers=new Markers();
  filter=new BattleFilter();
  last=-1;
  samples:number[][]=[];
  demoTime=0;
  sample(t:number,r:Race|null,f:Frame|null,state:string,fixture=false):Row{
    const me=r?.entries.find(c=>c.id===r.driverId);
    const deg=fixture?null:measuredDeg(state==="Demo");
    const o=fixture?defaults:deg==null?pit:{...pit,deg};
    const d=r&&f?compute(r,f.fuel,o,fixture?1:settings.reserve,fixture?22:laneLoss(r),this.filter):null;
    const k:Key={t,state,lap:r?.lap??0,time:r?.lapTime??0,distance:r?.distance??0,sector:r?.sector??1,
      invalid:r?.invalid??false,position:me?.place??0,fuel:f?.fuel.litres??0,pit:me?.inPits??false,
      flag:r?.flag??"",events:[],point:point(f),prediction:d?{box:d.plan?.recommended??null,
        fill:d.plan?.next??null,loss:d.loss,position:d.rejoin?.position??null,
        under:d.battle?.under??null,target:d.target?.id??null,gap:d.battle?.gap??null}:null};
    this.markers.observe(k,r,d?.pace??null);
    this.last=t;
    const inputs=this.samples;this.samples=[];
    return {sessionKey:r&&state==="live"?sessionKey(r):undefined,index:k,race:r,frame:f,inputs,service:d?{fill:d.fill,stop:d.stop,loss:d.loss,call:d.call,
      plan:d.plan?{...d.plan,stints:[]}:null,rejoin:{position:d.rejoin?.position},battle:d.battle,seq:o.sequential}:null};
  }
}
let capture=new Capture(),epoch=0,hz=60,demoStart=0,recordMock=false,armed=true;
let token="",autoSession:AutoSession|null=null;
let queue=Promise.resolve(),pending=0;
export async function start(r:Race|null,mock:boolean,origin:number,automatic=false){
  if(!desktop||tape.busy||!mayStart(tape.active,tape.recording))return;
  if(!r){tape.message="Waiting for scoring";return}
  tape.busy=true;armed=false;
  try{
    const header=meta(r,mock);
    if(automatic)header.autoKey=sessionKey(r);
    token=await cmd<string>("start","",header);
    autoSession=automatic?new AutoSession():null;
    autoSession?.begin(r,performance.now());
    epoch=performance.now();hz=header.hz;recordMock=mock;demoStart=(epoch-origin)/1000;
    capture=new Capture();tape.elapsed=0;tape.recording=true;tape.message="Recording";
  }catch(e){tape.message=String(e)}finally{tape.busy=false}
}
export async function stop(reason=""){
  if(!tape.recording)return;
  tape.recording=false;tape.busy=true;
  token="";autoSession=null;
  try{await queue;await cmd("stop");tape.message=reason||"Saved to session library"}
  catch(e){tape.message=String(e)}
  finally{tape.busy=false;await refresh()}
}
function append(data:Row){
  if(pending>=8){void stop("Recording stopped · IPC backlog");return}
  pending++;
  queue=queue.then(()=>cmd("append","",data)).catch(e=>{void stop(String(e))}).finally(()=>pending--);
  tape.elapsed=data.index.t;
}
function rollover(reason:string){
  if(!autoSession || !tape.recording)return;
  armed=true;
  void stop(reason);
}
export function collect(packet:Packet){
  if(tape.recording&&!recordMock && capture.samples.length<120)capture.samples.push(pack(performance.now()-epoch,packet));
}
export function scoring(r:Race|null,msg:Message,mock:boolean,origin:number){
  if(tape.active||mock)return;
  if(msg.state!=="live"&&!tape.recording)armed=true;
  const live=msg.state==="live" && r && sessionKey(r)?r:null;
  if(autoSession?.ended(live,performance.now())){
    rollover("Session ended · file saved");
    return;
  }
  if(!tape.busy&&tape.auto && armed && !tape.recording && live)void start(live,false,origin,true);
  if(!tape.recording||recordMock)return;
  const t=Math.round(performance.now()-epoch);
  const state=msg.state==="waiting" && /not found/i.test(msg.detail)?"not found":msg.state;
  if(t>capture.last && (t-capture.last>=485 || capture.markers.previous?.state!==state))
    append(capture.sample(t,r,msg.frame,state));
}
function demoPacket(t:number,stopped=false):Packet{
  const v=demoPoint(t);
  const number=1+Math.floor((t+8)/214.67)*2+v.number-2;
  const timing:[number,number,number,number]=[v.distance,number,v.time,v.sector];
  return stopped?[0,0,0,1,1,0,false,false,timing]:
    [v.speedKmh,v.gear,v.throttle,v.brake,v.clutch,v.steering,v.absActive,v.tcActive,timing];
}
export function attachSessions(){
  const off=[listen<string>("session-ended",e=>{if(e.payload===token)rollover("Disconnected · file saved")}),
    listen<string>("session-error",e=>void stop(e.payload)),listen("demo-capture",()=>{
    if(!tape.recording||!recordMock)return;
    const t=Math.round(performance.now()-epoch);
    if(capture.last>=0 && t-capture.last<490)return;
    for(let i=0;capture.demoTime<=t && i<120;i++,capture.demoTime+=1000/hz){
      capture.samples.push(pack(capture.demoTime,demoPacket(demoStart+capture.demoTime/1000)));
    }
    const {race,frame}=demo(demoStart+t/1000,pit.scenario);
    race.lap=1+Math.floor((demoStart+t/1000+8)/214.67)*2+race.lap-2;
    append(capture.sample(t,race,frame,"Demo"));
  })];
  return ()=>off.forEach(p=>void p.then(fn=>fn()));
}

let fixtureRows:Row[]=[];
function fixture(){
  if(fixtureRows.length)return;
  const c=new Capture();
  // Two clean laps, a cut and caution, then a stop with 36 s of service.
  const clock=(s:number)=>s-8-Math.max(0,Math.min(36,s-406));
  for(let i=0;i<=932;i++){
    const t=i*500,s=t/1000;
    const {race:r,frame:f}=demo(clock(s));
    r.lap=1+Math.floor((clock(s)+8)/214.67)*2+r.lap-2;
    r.elapsed=s;r.maxLaps=16;r.invalid=s>=256&&s<321;
    if(s>=273&&s<294)r.flag="FULL YELLOW";
    const me=r.entries[4];
    if(s>=65&&s<395){me.place=4;r.entries[3].place=5;r.entries[3].gap=24;r.entries.sort((a,b)=>a.place-b.place)}
    const rival=r.entries.find(e=>e.id===3)!;
    rival.inPits=s>=410&&s<458;
    if(s>=458){
      rival.pits=2;rival.gap=23.1;me.place=4;rival.place=5;
      r.entries.sort((a,b)=>a.place-b.place);
    }
    me.inPits=s>=396&&s<452;
    if(s>=452)me.pits=2;
    if(s>=406&&s<442){f.speedKmh=0;f.throttle=0;f.gear=0}
    f.fuel.litres=38-(r.lap-1+r.distance!/r.length)*3.16+Math.min(18,Math.max(0,s-406));
    f.fuel.lapsLeft=f.fuel.litres/3.16;
    for(let n=i?14:0;n>=0;n--){
      const ms=t-n*1000/30;
      c.samples.push(pack(ms,demoPacket(clock(ms/1000),ms>=406000&&ms<442000)));
    }
    fixtureRows.push(c.sample(t,r,f,"Demo",true));
  }
}
let cache:Row[]=[],generation=0;
function display(t:number,rows:Row[]){
  let i=0;
  while(i+1<rows.length && rows[i+1].index.t<=t)i++;
  const current=rows[i];
  if(!current)return;
  if(row!==current){
    const source=tape.id==="fixture"?fixtureRows:rows;
    const offset=source.indexOf(current);
    trace=source.slice(Math.max(0,offset-12),offset+2).flatMap(v=>v.inputs);
    row=current;
  }
  const fast=rows[i+1]?.inputs??[];
  let j=fast.length-1;
  while(j>=0&&fast[j][0]>t)j--;
  packet=j>=0?unpack(fast[j]):current.index.point;
}
export async function seek(t:number){
  if(!index.length)return;
  t=Math.max(index[0].t,Math.min(t,index[index.length-1].t));
  tape.pos=t;
  const gen=++generation;
  const i=locate(index,t);
  if(tape.id==="fixture"){display(t,fixtureRows.slice(i,i+2));return}
  if(!cache.length||t<cache[0].index.t||t>=cache[cache.length-1].index.t){
    tape.loading=true;
    try{
      const rows=await cmd<Row[]>("read",tape.id,Math.floor(t));
      if(gen!==generation)return;
      for(const v of rows)if(!Array.isArray(v.inputs)||!Array.isArray(v.index.point)||
        (v.frame&&(!Array.isArray(v.frame.tyres)||!Array.isArray(v.frame.relative)||!v.frame.fuel||
        !v.frame.tyres.every(x=>Array.isArray(x.tempsC)))) || (v.race&&!Array.isArray(v.race.entries)))throw Error("Invalid session data");
      for(const v of rows){
        const reviewed=index[locate(index,v.index.t)];
        if(reviewed?.t===v.index.t)v.index=reviewed;
      }
      cache=[...cache.filter(r=>r.index.t>=t-6500&&r.index.t<rows[0].index.t),...rows];
    }catch(e){tape.playing=false;tape.message=String(e);return}
    finally{if(gen===generation)tape.loading=false}
  }
  tape.loading=false;display(t,cache);
}
export async function open(id:string){
  if(tape.busy||!mayStart(tape.active,tape.recording))return;
  tape.busy=true;tape.message="";
  try{
    if(id==="fixture")fixture();
    const data=desktop?await cmd<{keys:Key[],meta:Meta}>("open",id):
      {keys:fixtureRows.map(v=>v.index),meta:meta(fixtureRows[0].race!,true,true)};
    tape.active=true;tape.id=id;
    if(desktop && data.meta.teremetyVersion==="0.5.0-beta.1" && data.meta.source==="LMU_Live"){
      const first=data.keys.find(k=>k.state==="live");
      if(first){
        const chunk=await cmd<Row[]>("read",id,first.t);
        if(!tape.active||id!==tape.id)return;
        const session=chunk.find(v=>v.race)?.race?.session;
        if(session!=null)reviewLegacy(data.keys,session,data.meta.length);
      }
    }
    const keys=data.keys;
    const analysis=await traceLaps(data.meta,keys,first=>desktop?
      cmd<number[][]>("trace",id,first):Promise.resolve(fixtureRows.slice(first,first+96).flatMap(r=>r.inputs)));
    if(!tape.active||id!==tape.id)return;
    const tyreBook=new TyreHistory();
    let previousStall:number|null=null;
    for(let first=0;first<keys.length;first+=128){
      const samples=desktop?await cmd<{tyres:Tyre[]|null;stall:number|null}[]>("tyres",id,first):
        fixtureRows.slice(first,first+128).map(v=>({tyres:v.frame?.tyres??null,stall:null}));
      if(!tape.active||id!==tape.id)return;
      samples.forEach(({tyres,stall},i)=>{
        const offset=first+i;
        markGarageReturn(keys[offset-1],keys[offset],previousStall,stall);
        previousStall=stall;
        const sample=replaySample(keys[offset],tyres,data.meta.length);
        if(sample)tyreBook.add(sample);
      });
    }
    // Publish the index after deriving markers from older recordings.
    index=keys;
    setReplay(tyreBook);
    laps=analysis;
    await seek(index[0].t);
  }catch(e){tape.message=String(e);if(tape.active)await closeReplay()}
  finally{tape.busy=false}
}
export async function closeReplay(){
  generation++;setReplay();tape.playing=false;
  if(desktop)await cmd("close");
  tape.active=false;tape.loading=false;tape.id="";row=null;packet=null;index=[];cache=[];trace=[];laps=[];
}
export async function action(op:string,id="",file?:File){
  if(tape.busy||tape.recording)return;
  tape.busy=true;tape.message="";
  try{
    if(op==="fixture"){
      fixture();
      if(desktop){
        id=library.find(x=>x.meta.fixture && x.meta.inputFormat===2 && x.count===fixtureRows.length)?.id??"";
        if(!id){
          id=await cmd<string>("start","",meta(fixtureRows[0].race!,true,true));
          try{
            for(let i=0;i<fixtureRows.length;i+=8){
              tape.message="Preparing Monza · "+Math.floor(i/fixtureRows.length*100)+"%";
              await cmd("append","",fixtureRows.slice(i,i+8));
            }
          }finally{await cmd("stop")}
          await refresh();
        }
      }else id="fixture";
      if(desktop)fixtureRows=[];
      tape.busy=false;await open(id);return;
    }
    if(op==="import"&&file){
      if(!file.size||file.size>250000000)throw Error("Choose a session up to 250 MB");
      for(let i=0;i<file.size;i+=131072){
        const bytes=Array.from(new Uint8Array(await file.slice(i,i+131072).arrayBuffer()));
        await cmd("import","",{first:i===0,last:i+bytes.length>=file.size,bytes});
      }
      tape.message="Imported";
    }else if(op==="export")tape.message="Saved · "+await cmd<string>("export",id);
    else if(op==="delete")await cmd("delete",id);
    await refresh();
  }catch(e){tape.message=String(e)}finally{tape.busy=false}
}
