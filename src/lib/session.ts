import type {Frame,Race} from "./types";
import type {Lap,Point,Delta} from "./laps";
import type {Packet} from "./inputs.svelte";

export type Meta={schemaVersion:1;teremetyVersion:string;track:string;car:string;class:string;length:number;
  source:"Demo"|"LMU_Live";created:string;hz:number;rule:string;remaining:number|null;maxLaps:number|null;fixture?:boolean;inputFormat?:number;autoKey?:string};
export type Forecast={box:number|null;fill:number|null;loss:number|null;position:number|null;under:number|null;target:number|null;gap:number|null};
export type Key={t:number;state:string;lap:number;distance:number;time:number;sector:number;invalid:boolean;
  position:number;fuel:number;pit:boolean;flag:string;events:string[];point:Packet;prediction:Forecast|null;
  actual?:Partial<Forecast>;diff?:Partial<Forecast>};
export type Row={sessionKey?:string;service?:Pick<ReturnType<typeof import('./strategy').compute>,'fill'|'loss'|'stop'|'call'|'plan'|'battle'> & {seq:boolean;rejoin:{position?:number|null}} | null;index:Key;race:Race|null;frame:Frame|null;inputs:number[][]};
export const mayStart=(playing:boolean,recording:boolean)=>!playing&&!recording;
export const writesLive=(playing:boolean,source:string)=>!playing && source==="LMU_Live";
export function pack(t:number,p:Packet){
  const data=[Math.round(t),Math.round(p[0]*10),p[1],Math.round(p[2]*1000),Math.round(p[3]*1000),
    p[4]==null?-1:Math.round(p[4]*1000),Math.round(p[5]*10),Number(p[6])+2*Number(p[7])];
  const timing=p[8];
  if(timing && timing.every(Number.isFinite)){
    const [distance,number,time,sector]=timing;
    if(distance>=0 && number>0 && time>=0)data.push(Math.round(distance*100),number,Math.round(time*1000),sector);
  }
  return data;
}
export function unpack(p:number[]):Packet{
  return [p[1]/10,p[2],p[3]/1000,p[4]/1000,p[5]<0?null:p[5]/1000,p[6]/10,!!(p[7]&1),!!(p[7]&2)];
}
export function difference(actual:Partial<Forecast>,plan:Forecast|null){
  const result:Partial<Forecast>={};
  for(const k of ["box","fill","loss","position","under"] as const){
    const a=actual[k],b=plan?.[k];
    result[k]=a!=null && b!=null && Number.isFinite(a-b)?a-b:null;
  }
  return result;
}
export function sessionKey(r:Race){
  const car=r.entries.find(c=>c.id===r.driverId);
  return car?JSON.stringify([r.session,r.track,r.length,r.driverId,car.car,car.class]):undefined;
}
export class AutoSession {
  key:string|undefined;
  elapsed=0;
  lastLive=0;
  begin(r:Race,now:number){
    this.key=sessionKey(r);this.elapsed=r.elapsed;this.lastLive=now;
  }
  ended(r:Race|null,now:number){
    if(!this.key)return false;
    if(now-this.lastLive>=20000)return true;
    if(!r)return false;
    const key=sessionKey(r);
    if(!key)return false;
    if(key!==this.key || r.elapsed+1<this.elapsed)return true;
    this.elapsed=r.elapsed;this.lastLive=now;
    return false;
  }
}

function legacyGarage(p:Key,k:Key){
  return k.pit && k.distance<0 && k.point[0]<1 &&
    (k.flag==="FINISHED" || k.fuel>p.fuel+1) && !p.pit;
}

export function markGarageReturn(p:Key|undefined,k:Key,previousStall:number|null|undefined,stall:number|null|undefined){
  if(!p || p.state!==k.state || previousStall!==0 || stall!==1)return;
  k.events=k.events.filter(e=>!["Lap Completed","Pit In","Invalid / Cut Track","Overtake","Garage Return"].includes(e));
  k.events.push("Garage Return");
  delete k.actual;
  delete k.diff;
}
function crossed(p:Key,k:Key,length:number){
  return k.lap===p.lap+1 && length>0 && p.distance>=length*.8 &&
    k.distance>=0 && k.distance<=length*.2 && k.t-p.t<=1800;
}
// Upgrade derived markers in memory only. Old yellow labels cannot be verified.
export function reviewLegacy(keys:Key[],session:number,length:number){
  for(let i=1;i<keys.length;i++){
    const k=keys[i],p=keys[i-1];
    if(k.state!=="live"||p.state!=="live")continue;
    if(legacyGarage(p,k)){
      k.events=k.events.filter(e=>!["Lap Completed","Pit In","Invalid / Cut Track","Overtake"].includes(e));
      k.events.push("Garage Return");delete k.actual;
    }else if(session<10){
      k.events=k.events.map(e=>e==="Overtake"?"Position Improved":e);
    }
    if(!crossed(p,k,length))k.events=k.events.filter(e=>e!=="Lap Completed");
  }
}

export class Markers {
  private grid=new Map<number,{place:number;pit:boolean;stops:number}>();
  previous:Key|null=null;
  private previousStall:number|undefined;
  entry:Key|null=null;
  duel:{plan:Forecast;stops:number;lap:number}|null=null;
  observe(k:Key,r:Race|null,pace:number|null){
    const old=this.grid;
    const cars=r?.entries??[];
    this.grid=new Map(cars.map(c=>[c.id,{place:c.place,pit:c.inPits,stops:c.pits}]));
    const p=this.previous;
    this.previous=k;
    const previousStall=this.previousStall;
    const stall=r?.rawFlags?.inGarageStall;
    this.previousStall=stall;
    if(p?.state!==k.state)k.events.push((p?p.state+" → ":"")+k.state);
    if(!r || !p || p.state!==k.state){this.entry=null;this.duel=null;return}
    if(stall===1 || (stall==null && legacyGarage(p,k))){
      if(stall===1)markGarageReturn(p,k,previousStall,stall);
      else k.events.push("Garage Return");
      this.entry=null;this.duel=null;return;
    }
    const completed=crossed(p,k,r.length);
    if(completed)k.events.push("Lap Completed");
    if(k.invalid && !p.invalid)k.events.push("Invalid / Cut Track");
    if(k.flag!==p.flag && /YELLOW|FCY|SC/.test(k.flag)) k.events.push(k.flag);
    const me=cars.find(c=>c.id===r.driverId);
    const improved=k.position>0 && p.position>k.position && !k.pit && !p.pit;
    const racing=r.session>=10&&r.session<=13;
    if(improved && !racing)k.events.push("Position Improved");
    if(improved && racing && me && !me.inPits &&
      old.get(me.id)?.pit===false && old.get(me.id)?.stops===me.pits &&
      cars.some(c=>{
        const before=old.get(c.id);
        return c.id!==me.id && before && before.place>0 && before.place<p.position &&
          c.place>k.position && !before.pit && !c.inPits && before.stops===c.pits && c.status<2;
      }))k.events.push("Overtake");
    if(k.pit && !p.pit){
      this.entry=p;k.events.push("Pit In");
      const plan=p.prediction;
      const rival=r.entries?.find(c=>c.id===plan?.target);
      this.duel=racing && plan && plan.gap!=null && plan.under!=null && rival && !rival.inPits?
        {plan,stops:rival.pits,lap:k.lap}:null;
      k.prediction=p.prediction;
    }
    if(!k.pit && p.pit){
      k.events.push("Pit Out");
      const e=this.entry;
      this.entry=null;
      if(e){
        const distance=k.lap-e.lap+(k.distance-e.distance)/r.length;
        const lost=pace && distance>=0?(k.t-e.t)/1000-distance*pace:null;
        k.prediction=e.prediction;
        k.actual={box:e.lap,position:k.position||null,fill:Math.max(0,k.fuel-e.fuel),
          loss:lost!=null && Number.isFinite(lost) && lost>=0?lost:null};
        k.diff=difference(k.actual,k.prediction);
      }
    }
    if(this.duel && !k.pit && !k.actual){
      const {plan,stops,lap}=this.duel;
      const rival=r.entries?.find(c=>c.id===plan.target);
      const me=r.entries?.find(c=>c.id===r.driverId);
      if(k.lap>lap+3)this.duel=null;
      else if(rival && me && rival.class===me.class && rival.pits>stops && !rival.inPits &&
        me.lapsDown===rival.lapsDown && me.gap!=null && rival.gap!=null && (me.gap>0||me.place===1) &&
        (rival.gap>0||rival.place===1) && pace && Math.abs(me.gap-rival.gap)<pace){
        k.events.push("Undercut settled");
        k.prediction=plan;
        k.actual={under:plan.gap!-(me.gap-rival.gap)};
        k.diff=difference(k.actual,plan);
        this.duel=null;
      }
    }
    if(completed && !k.actual){
      k.actual={position:k.position||null};
    }
  }
}

export function locate(keys:Key[],t:number){
  let lo=0,hi=keys.length;
  while(lo+1<hi){const mid=(lo+hi)>>1;if(keys[mid].t<=t)lo=mid;else hi=mid}
  return lo;
}

// Resample only complete, contiguous laps. Never write reconstructed laps into the PB library.
export function extract(meta:Meta,keys:Key[]):Lap[]{
  if(!Number.isFinite(meta.length)||meta.length<500||meta.length>40000)return [];
  const result:Lap[]=[];
  let start=0;
  for(let i=1;i<keys.length;i++){
    const next=keys[i];
    if(next.lap===keys[start].lap)continue;
    const samples=keys.slice(start,i);
    start=i;
    const first=samples[0],last=samples[samples.length-1];
    if(next.lap!==first.lap+1||first.time>1.5||first.distance>120||last.distance<meta.length-150||
      samples.length<10||samples.some((p,j)=>!p.lap || !Number.isFinite(p.distance+p.time) ||
        (j && (p.t-samples[j-1].t>1800||p.distance<samples[j-1].distance-5)))) continue;
    const total=last.time+(next.t-last.t)/1000-next.time;
    if(!Number.isFinite(total)||total<=10)continue;
    samples.unshift({...first,distance:0,time:0});
    samples.push({...last,distance:meta.length,time:total});
    let j=1;
    const points:Point[]=[];
    for(let n=0;n<=Math.ceil(meta.length/5);n++){
      const distance=Math.min(meta.length,n*5);
      while(j<samples.length-1 && samples[j].distance<distance)j++;
      const a=samples[j-1],b=samples[j];
      const w=Math.min(1,Math.max(0,(distance-a.distance)/Math.max(.001,b.distance-a.distance)));
      const mix=(x:number,y:number)=>x+(y-x)*w;
      const val=(i:number)=>mix(Number(a.point[i]),Number(b.point[i]));
      points.push({distance,lapTime:mix(a.time,b.time),speedKph:val(0),gear:a.point[1],throttle:val(2),
        brake:val(3),clutch:a.point[4]==null?null:val(4),steering:val(5),abs:a.point[6],tc:a.point[7],
        sector:a.sector,trackX:null,trackZ:null});
    }
    const s1=samples.find(x=>x.sector===2)?.time,s2=samples.find(x=>x.sector===3)?.time;
    result.push({version:1,source:"Imported",length:meta.length,track:meta.track,car:meta.car,class:meta.class,
      total,number:first.lap,points,valid:!samples.some(p=>p.invalid||p.pit||/YELLOW|FCY|SC/.test(p.flag)),
      sectors:[s1??null,s1&&s2?s2-s1:null,s2?total-s2:null]});
    if(result.length>=120)break;
  }
  return result;
}
export function replayDelta(k:Key,lap?:Lap):Delta|null{
  if(!lap||!k.lap)return null;
  const p=lap.points[Math.min(lap.points.length-1,Math.max(0,Math.round(k.distance/5)))];
  const delta=k.time-p.lapTime;
  return [delta,lap.total+delta,[null,null,null],0];
}

// Read up to 96 blocks at once and retain only the in-progress lap at input rate.
export async function traceLaps(meta:Meta,keys:Key[],load:(start:number)=>Promise<number[][]>){
  const fallback=extract(meta,keys);
  if(meta.inputFormat!==2 || !keys.length)return fallback;
  const fast=new Map<number,Lap>();
  let current:Key[]=[],cursor=0;
  for(let first=0;first<keys.length && fast.size<120;first+=96){
    for(const p of await load(first)){
      if(p.length!==12 || !p.every(Number.isFinite))continue;
      const [t,cm,lap,ms,sector]=[p[0],p[8],p[9],p[10],p[11]];
      if(!Number.isInteger(lap)||lap<1||cm<0||cm>meta.length*100||ms<0)continue;
      while(cursor+1<keys.length && keys[cursor].t<t)cursor++;
      const near=keys[cursor].lap===lap?keys[cursor]:keys[Math.max(0,cursor-1)];
      const k={...near,t,lap,time:ms/1000,distance:cm/100,sector,point:unpack(p)};
      const prev=current.at(-1);
      if(prev && lap!==prev.lap){
        if(lap===prev.lap+1 && t-prev.t<500 && current.length>10){
          const [result]=extract(meta,[...current,k]);
          if(result){
            const slow=fallback.find(l=>l.number===result.number);
            if(slow&&!slow.valid)result.valid=false;
            fast.set(result.number,result);
          }
        }
        current=[];
      }
      if(current.length && (t-prev!.t>500||t<prev!.t||k.time<prev!.time-.05))current=[];
      if(current.length && prev!.distance===k.distance)continue;
      if(current.length<240000)current.push(k);
    }
  }
  const all=new Map(fallback.map(l=>[l.number,l]));
  for(const [n,lap] of fast)all.set(n,lap);
  return Array.from(all.values()).sort((a,b)=>a.number-b.number).slice(0,120);
}
