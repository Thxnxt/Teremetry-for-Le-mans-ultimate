import {History,analyse,initial,demoStints,strategyDeg,type Config,type Sample} from "./tyres";
import type {Race,Frame,Tyre} from "./types";
import type {Key} from "./session";

const prefs="teremety.tyres.v1";
export const config=$state({...initial,measured:false});
function read(){
  try{Object.assign(config,JSON.parse(localStorage.getItem(prefs)??"{}"))}catch{}
}
read();
window.addEventListener("storage",e=>{if(e.key===prefs)read()});
export function saveTyres(){
  for(const key of Object.keys(initial) as (keyof Config)[]){
    if(!Number.isFinite(config[key])||config[key]<0)config[key]=initial[key];
  }
  config.warning=Math.min(100,Math.max(1,config.warning));
  config.cliff=Math.min(config.warning-1,config.cliff);
  config.high=Math.max(config.low+1,config.high);
  config.horizon=Math.min(100,Math.max(1,Math.round(config.horizon)));
  localStorage.setItem(prefs,JSON.stringify(config));
}
let live=new History();
let session="";
let version=$state(0);
let replay=$state.raw<History|undefined>();
let demo:History|undefined;
const demoBook=()=>demo??=demoStints();
export const books={
  get live(){void version;return live.stints.slice()},
  get replay(){return replay?.stints??[]},
  get demo(){return demoBook().stints}
};
export function currentSummary(mock:boolean){
  const list=mock?books.demo:books.live;
  const current=list.at(-1);
  return current?analyse(current,config):undefined;
}
export function measuredDeg(mock:boolean){
  return config.measured?strategyDeg(true,currentSummary(mock)):null;
}
// The launcher already receives scoring while hidden. Sample by simulation time
// so a throttled WebView timer cannot skip a stop. No Inputs subscription.
const channel=new BroadcastChannel("teremety-stints");
export function sampleTyres(r:Race,f:Frame,hud:boolean){
  const prev=live.last;
  if(prev && r.elapsed>=prev.t && r.elapsed-prev.t<0.5 && r.lap===prev.lap)return;
  const me=r.entries.find(c=>c.id===r.driverId);
  if(!me)return;
  const id=JSON.stringify([r.track,r.length,r.session,me.id,me.car]);
  if(session!==id){session=id;live=new History()}
  const sample:Sample={t:r.elapsed,lap:r.lap,time:r.lapTime??0,invalid:r.invalid??true,
    fraction:r.distance!=null&&r.length>0?r.distance/r.length:undefined,
    flag:r.flag,pit:me.inPits,fuel:f.fuel.litres,tyres:f.tyres};
  live.add(sample);
  version++;
  if(hud)channel.postMessage({session,sample});
}
export function attachTyres(launcher:boolean){
  let synced=false;
  channel.onmessage=({data})=>{
    if(launcher){
      if(data.request)channel.postMessage({session,history:live});
      return;
    }
    if(data.history){
      live=Object.assign(new History(),data.history);
      synced=true;
    }else if(data.sample && synced){
      if(session!==data.session)live=new History();
      live.add(data.sample);
    }else return;
    session=data.session;version++;
  };
  if(!launcher)channel.postMessage({request:true});
  return ()=>{channel.onmessage=null};
}
export function setReplay(book?:History){replay=book}
export function replaySample(key:Key,wheels:Tyre[]|null,length:number):Sample|null{
  if(!wheels||!key.lap)return null;
  return {t:key.t/1000,lap:key.lap,fraction:length>0?key.distance/length:undefined,time:key.time,invalid:key.invalid,pit:key.pit,
    flag:key.flag,fuel:key.fuel,tyres:wheels};
}
