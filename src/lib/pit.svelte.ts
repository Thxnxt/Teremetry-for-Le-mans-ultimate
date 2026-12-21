import {measuredDeg} from "./tyres.svelte";
import {BattleFilter,compute,defaults} from "./strategy";
import type {Frame,Race} from "./types";

const key = "teremety.pit.v1";
export const pit = $state({markers:{} as Record<string,number>, ...defaults, losses:{} as Record<string,number>});

function read() {
  try {
    const stored = JSON.parse(localStorage.getItem(key) ?? "{}");
    Object.assign(pit,stored);
  } catch { /* Optional preferences */ }
}
read();
window.addEventListener("storage", e => {if(e.key === key) read()});
export function savePit() {
  if (!(pit.rate>0)) pit.rate=2.5;
  if (!(pit.litres>=0 && pit.litres<=250)) pit.litres=30;
  if (!(pit.tyreSeconds>=0)) pit.tyreSeconds=24;
  for(const k of ["buffer","warmup","gain","deg","targetLoss"] as const)
    if(!Number.isFinite(pit[k])||pit[k]<0) pit[k]=defaults[k];
  localStorage.setItem(key,JSON.stringify(pit));
}
export function trackKey(r:Race) {
  return JSON.stringify([r.track,r.length]);
}
export function pitDistance(r:Race, sample:boolean) {
  const marker = sample ? 5660 : pit.markers[trackKey(r)];
  if (marker == null || r.distance == null || marker < 0 || marker >= r.length) return null;
  return (marker-r.distance+r.length)%r.length;
}

export const desk=$state({page:""});
const measurementKey="teremety.lane-estimates.v1";
export const measured=$state<Record<string,number>>({});
function loadMeasurement(){
  try {Object.assign(measured,JSON.parse(localStorage.getItem(measurementKey)??"{}"))}
  catch { /* Optional estimate */ }
}
loadMeasurement();
window.addEventListener("storage",e=>{if(e.key===measurementKey)loadMeasurement()});
export const outlook={get data(){return current},set data(value:ReturnType<typeof compute>|null){current=value}};
let current=$state.raw<ReturnType<typeof compute>|null>(null);
export function laneDefault(track:string) {
  return /monza/i.test(track)?22:/spa/i.test(track)?25:24;
}
export function laneLoss(r:Race) {
  const n=pit.losses[trackKey(r)];
  return Number.isFinite(n)&&n>=0?n:laneDefault(r.track);
}

export function startStrategy(read:()=>{r:Race|null,f:Frame|null,mock:boolean,margin:number}) {
  const battle=new BattleFilter();
  let lastKey="",lastTime=0,wasIn:boolean|undefined;
  let entry:{time:number,at:number,stationary:number}|null=null;
  function tick(){
    const {r,f,mock,margin}=read();
    if(!r||!f){battle.reset();outlook.data=null;entry=null;wasIn=undefined;return}
    const o={...pit,deg:measuredDeg(mock)??pit.deg};
    for(const key of ["rate","litres","tyreSeconds","buffer","warmup","gain","deg","targetLoss"] as const)
      if(!(o[key]>=0&&Number.isFinite(o[key]))) o[key]=defaults[key];
    if(!o.rate)o.rate=defaults.rate;
    const session=JSON.stringify([mock,mock?o.scenario:null,trackKey(r),r.session,r.driverId]);
    const dt=r.elapsed-lastTime;
    if(session!==lastKey||dt<0||dt>2){
      battle.reset();
      entry=null;wasIn=undefined;
    }
    const data=compute(r,f.fuel,o,margin,laneLoss(r),battle);
    outlook.data=data;
    lastTime=r.elapsed;lastKey=session;
    const inPit=r.entries.find(c=>c.id===r.driverId)?.inPits;
    if(mock||inPit==null||data.now==null||!f.fuel.cleanPace){entry=null;wasIn=undefined;return}
    if(inPit && wasIn===false) entry={time:r.elapsed,at:data.now,stationary:0};
    if(entry && inPit && f.speedKmh<1) entry.stationary+=dt;
    if(entry && !inPit){
      const distance=data.now-entry.at;
      const loss=r.elapsed-entry.time-entry.stationary-distance*f.fuel.cleanPace;
      if(distance>0&&distance<.6&&loss>0&&loss<120) {
        measured[trackKey(r)]=Math.round(loss*10)/10;
        try {localStorage.setItem(measurementKey,JSON.stringify(measured))}
        catch { /* Keep the estimate for this window. */ }
      }
      entry=null;
    }
    wasIn=inPit;
  }
  tick();
  const timer=setInterval(tick,500);
  return ()=>{clearInterval(timer);outlook.data=null};
}
