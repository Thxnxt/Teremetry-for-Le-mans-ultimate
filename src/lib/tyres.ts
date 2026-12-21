import type {Tyre} from "./types";
import {service,defaults} from "./strategy.ts";

export const wheels=["FL","FR","RL","RR"];
export const initial={warning:30,cliff:20,effect:.032,density:.75,low:80,high:100,horizon:10};
export type Config=typeof initial;
type N=number|null;
const finite=(n:unknown):n is number=>typeof n==="number" && Number.isFinite(n);
const life=(v:unknown):N=>finite(v)&&v>0&&v<=100?v:null;
export function mean(values:N[]){
  const ok=values.filter(finite);
  return ok.length?ok.reduce((a,b)=>a+b,0)/ok.length:null;
}
export function corrected(time:number,start:number,fuel:number,c:Config){
  const value=time+(start-fuel)*c.density*c.effect;
  return finite(value)&&time>0&&start>=0&&fuel>=0?value:null;
}
export function thermal(t:Tyre,i:number){
  function imo(v?:number[]|null):N[]{
    if(v?.length!==3||!v.every(finite))return [null,null,null];
    return i%2===0?[...v].reverse():v;
  }
  const surface=imo(t.tempsC);
  const [inside,middle,outside]=surface;
  const spread=inside!=null&&outside!=null?inside-outside:null;
  const crown=inside!=null&&middle!=null&&outside!=null?middle-(inside+outside)/2:null;
  return [...surface,t.carcassC??null,...imo(t.innerC),t.pressureKpa??null,spread,crown];
}
export function target(t:Tyre,c:Config){
  const raw=t.optimalC;
  const v=finite(raw)&&raw>200?raw-273.15:raw;
  return finite(v)&&v>=40&&v<=160?{low:v-5,high:v+5,assumed:false}:{low:c.low,high:c.high,assumed:true};
}
export function compound(t:Tyre){
  if(!t)return "N/A";
  return t.compoundName || (t.compoundIndex?"#"+t.compoundIndex:t.compoundType?"Type "+t.compoundType:"N/A");
}
type Stat={sum:number;count:number;max:N};
type Lap={lap:number;fuel:number;time:number;end:N[];loss:N[]};
export type Sample={lap:number;fraction?:number;t:number;time:number;fuel:number;flag:string;invalid:boolean;pit:boolean;tyres:Tyre[]};
function position(s:Sample){
  return s.lap+(finite(s.fraction)?Math.min(1,Math.max(0,s.fraction)):0);
}
function newStint(s:Sample){
  return {fittedAt:position(s),age:0,start:s.fuel,latest:s.tyres,laps:[] as Lap[],stats:wheels.map(()=>Array.from({length:10},():Stat=>({sum:0,count:0,max:null})))};
}
export type Stint=ReturnType<typeof newStint>;
function changed(before:Tyre[],after:Tyre[]){
  return after.some((t,i)=>{
    const old=before[i],a=life(old.lifePct),b=life(t.lifePct);
    return (a!=null&&b!=null&&b-a>=2)||
      (!!old.compoundIndex&&!!t.compoundIndex&&old.compoundIndex!==t.compoundIndex)||
      (!!old.compoundName&&!!t.compoundName&&old.compoundName!==t.compoundName);
  });
}
export class History {
  stints:Stint[]=[];
  first?:Sample;
  last?:Sample;
  dirty=true;
  beforePit?:Tyre[];
  add(s:Sample){
    if(s.tyres?.length!==4||!s.tyres.every(Boolean)||!finite(s.fuel)||!finite(s.time)||s.lap<1)return;
    const prev=this.last;
    if(!prev||s.t<prev.t||s.lap<prev.lap){
      this.stints=[newStint(s)];this.beforePit=undefined;this.first=s;this.dirty=true;
    }
    let stint=this.stints[this.stints.length-1];
    if(s.pit&&!prev?.pit)this.beforePit=prev?.tyres;
    if(!s.pit&&prev?.pit){
      if(this.beforePit&&changed(this.beforePit,s.tyres)){
        stint=newStint(s);this.stints.push(stint);
      }
      this.beforePit=undefined;
      this.dirty=true;
    }
    if(prev&&s.lap>prev.lap){
      const a=this.first!;
      const time=s.t-a.t+a.time-s.time;
      if(!this.dirty && !s.pit && s.lap===a.lap+1 && s.t-prev.t<2 && time>10 && finite(time)){
        const end=prev.tyres.map(t=>life(t.lifePct));
        const loss=end.map((v,i)=>{
          const start=life(a.tyres[i].lifePct);
          return v!=null&&start!=null&&v<=start?start-v:null;
        });
        stint.laps.push({lap:a.lap,fuel:a.fuel,time,end,loss});
      }
      this.first=s;this.dirty=!!prev.pit||s.time>2;
    }
    this.dirty ||= s.lap<=1 || s.invalid || s.pit || !["GREEN","BLUE"].includes(s.flag) ||
      !!prev && (s.t-prev.t>2 || s.fuel>prev.fuel+.1) || s.tyres.some(t=>t.flat);
    // Age includes caution, invalid and refuelling laps. Never backfill unknown history.
    stint.age=Math.max(stint.age,position(s)-stint.fittedAt);
    stint.latest=s.tyres;
    if(!s.pit)s.tyres.forEach((wheel,i)=>thermal(wheel,i).forEach((v,j)=>{
      if(!finite(v))return;
      const a=stint.stats[i][j];
      a.sum+=v;a.count++;a.max=Math.max(a.max??v,v);
    }));
    this.last=s;
  }
}
export function analyse(stint:Stint,c:Config){
  const rows=stint.laps.map(l=>({...l,pace:corrected(l.time,stint.start,l.fuel,c)}));
  const x=mean(rows.map(l=>l.lap)),y=mean(rows.map(l=>l.pace));
  let slope:N=null;
  if(rows.length>=3&&x!=null&&y!=null&&rows.every(l=>l.pace!=null)){
    const denom=rows.reduce((sum,l)=>sum+(l.lap-x)**2,0);
    if(denom>0)slope=rows.reduce((sum,l)=>sum+(l.lap-x)*(l.pace!-y),0)/denom;
  }
  const tyres=stint.latest.map((wheel,i)=>{
    const rate=mean(rows.map(r=>r.loss[i]));
    const remaining=life(wheel.lifePct);
    const until=(threshold:number)=>remaining==null?null:remaining<=threshold?0:
      rate!=null&&rate>0?(remaining-threshold)/rate:null;
    const stats=stint.stats[i].map(a=>({avg:a.count?a.sum/a.count:null,max:a.max}));
    return {name:wheels[i],rate,remaining,warn:until(c.warning),cliff:until(c.cliff),stats,wheel};
  });
  const limit=tyres.filter(t=>t.cliff!=null).sort((a,b)=>a.cliff!-b.cliff!)[0];
  return {age:stint.age,rows,tyres,slope,limit,avg:mean(rows.map(l=>l.time)),pace:y,
    compound:[...new Set(stint.latest.map(compound))].join(" / ")};
}
export type Summary=ReturnType<typeof analyse>;
export function strategyDeg(enabled:boolean,s?:Summary){
  return enabled&&s&&s.rows.length>=3&&finite(s.slope)?Math.max(0,s.slope):null;
}
export function decide(s:Summary|undefined,o:typeof defaults,fill:number,n:number){
  if(!finite(fill)||fill<0||!(o.rate>0))return {call:"INSUFFICIENT DATA",net:null,cost:null,gain:null};
  const cost=service({...o,tyres:4},fill).stationary-service({...o,tyres:0},fill).stationary;
  if(!s||!finite(s.slope)||s.rows.length<3||!s.limit||s.tyres.some(t=>t.cliff==null)||
     !finite(cost)||!finite(n)||n<=0||!finite(o.warmup)||!Number.isInteger(n))return {call:"INSUFFICIENT DATA",net:null,cost,gain:null};
  // Parallel linear trends. Fresh tyres reset the accumulated pace penalty.
  const gain=Math.max(0,s.slope)*s.age*n-o.warmup;
  const net=gain-cost;
  const critical=s.limit.cliff!<=n||s.tyres.some(t=>t.wheel.flat);
  return {call:critical||net>0?"CHANGE TYRES":"DOUBLE STINT",cost,gain,net,critical};
}
export function demoStints(){
  const history=new History();
  let t=0;
  for(let lap=1;lap<=18;lap++){
    const pit=lap===9;
    const age=lap<9?lap-1:lap-10;
    const duration=pit?150:(lap<9?107+age*.22:106.6+age*.11);
    for(let second=0;second<duration;second++){
      const fraction=second/duration;
      const fresh=lap>9;
      const wear=Math.max(0,age+fraction);
      const tyres=wheels.map((_,i):Tyre=>{
        const hot=!fresh && i===0;
        return {lifePct:100-wear*[2.5,1.95,1.75,1.6][i],
          tempsC:[hot?106+wear:88+i,91+i,93+i],innerC:[85+i,87+i,89+i],carcassC:88+i,
          pressureKpa:185+i,flat:false,brakeC:440+i*10,compoundIndex:fresh?2:1,compoundName:fresh?"Soft":"Medium",optimalC:90};
      });
      history.add({lap,fraction,t:t+duration*fraction,time:duration*fraction,fuel:70-3*wear,tyres,pit,invalid:false,flag:"GREEN"});
    }
    t+=duration;
  }
  return history;
}
