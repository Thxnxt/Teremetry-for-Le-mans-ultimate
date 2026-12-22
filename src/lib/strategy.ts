import type {Fuel,Race,Entry} from "./types";

export const defaults = {
  rate:2.5, tyreSeconds:24, tyres:4, sequential:false, buffer:0, litres:30,
  extra:false, warmup:0, gain:1.4, deg:1.1, targetLoss:46, pitted:false,
  target:null as number|null, extended:false, scenario:"A"
};
type Options = typeof defaults;
const positive=(x:number|null|undefined):x is number=>x!=null && x>0 && Number.isFinite(x);
const clamp=(x:number,min:number,max:number)=>Math.min(max,Math.max(min,x));

export function service(o:Options, litres:number) {
  const fill=litres/o.rate, tyres=o.tyreSeconds*o.tyres/4;
  return {fill,tyres,stationary:(o.sequential?fill+tyres:Math.max(fill,tyres))+o.buffer};
}

export function raceClock(r:Race, now:number, pace:number|null, extra:boolean) {
  const {remaining,leaderLaps:n,leaderLapDist:d,leaderPace:t,length}=r;
  const timed=remaining!=null && Number.isFinite(remaining) && remaining>=0;
  const leader=timed && n!=null && Number.isSafeInteger(n) && n>=0 && positive(length)
    && d!=null && d>=0 && d<length && positive(t);
  let seconds=timed?remaining:null;
  if(leader){
    const at=n+d/length;
    const flagLap=Math.ceil(at+remaining/t-1e-8)+Number(extra);
    seconds=Math.max(0,(flagLap-at)*t);
  }
  const source=!timed?"Lap limit":!positive(pace)?"Pace N/A":leader?"Overall leader":"Fallback · own pace";
  // The player finishes at their first crossing at or after the overall flag.
  const timedEnd=seconds!=null && positive(pace)
    ? Math.ceil(now+seconds/pace-1e-8)+Number(!leader && extra):Infinity;
  const line=Math.min(positive(r.maxLaps)?r.maxLaps:Infinity,timedEnd);
  const end=r.session>=10 && r.session<=13 && r.flag!=="FINISHED"
    && Number.isFinite(line) && line>now?line:null;
  return {end,source,seconds};
}

export function finishLine(r:Race, now:number, pace:number|null, extra:boolean) {
  return raceClock(r,now,pace,extra).end;
}

export function planStints(now:number,end:number,f:Fuel,margin:number) {
  const burn=f.perLap;
  if(!positive(burn)||!positive(f.capacity)||!(f.litres>=0 && f.litres<=f.capacity+0.1)
    ||!Number.isFinite(now+end+margin)||end<=now||margin<0) return null;
  const ve=positive(f.energyPerLapPct) && f.energyPct!=null && f.energyPct>=0 && f.energyPct<=100.1
    ? {left:f.energyPct/f.energyPerLapPct,full:100/f.energyPerLapPct}:null;
  const tank=f.litres/burn, range=Math.min(tank,ve?.left??Infinity);
  const full=Math.min(f.capacity/burn,ve?.full??Infinity);
  const laps=end-now, need=(laps+margin)*burn, add=Math.max(0,need-f.litres);
  const latest=Math.floor(now+range+1e-8), first=Math.floor(now)+1;
  const leg=Math.floor(full+1e-8), finalLeg=Math.floor(full-margin+1e-8);
  const stops=range+1e-8>=laps+margin?0:
    leg<1 || finalLeg<1 ? Infinity:1+Math.max(0,Math.ceil((end-latest-finalLeg)/leg));
  const feasible=stops<=500 && (!stops || (latest>=first && end>first));
  const earliest=feasible && stops?Math.max(first,end-finalLeg-(stops-1)*leg):null;
  const boxes:number[]=[];
  let start=now;
  if(feasible) for(let i=stops;i>0;i--) {
    const min=Math.max(Math.floor(start)+1,end-finalLeg-(i-1)*leg);
    const max=Math.min(i===stops?latest:start+leg,end-i);
    // Balance the distances, including the finish reserve, over remaining stints.
    const box=clamp(Math.round(start+(end-start+margin)/(i+1)),min,max);
    if(box<min) return null;
    boxes.push(box);
    start=box;
  }
  let fuel=f.litres;
  start=now;
  const stints=feasible?[...boxes,end].map((line,i)=>{
    const initial=fuel;
    fuel=Math.max(0,fuel-(line-start)*burn);
    const next=boxes[i+1]??end;
    const fill=line===end?0:Math.max(0,(next-line+(next===end?margin:0))*burn-fuel);
    const row={start,line,initial,left:fuel,fill};
    fuel+=fill;
    start=line;
    return row;
  }):[];
  // One less visit still requires integer pit laps and room for the reserve.
  function reaches(rate:number) {
    if(!stops||!Number.isFinite(stops)) return false;
    const left=Math.min(f.litres/rate,ve?.left??Infinity);
    if(left>=laps+margin) return true;
    const after=Math.min(f.capacity/rate,ve?.full??Infinity);
    const last=Math.floor(now+left);
    return stops>1 && last>=first && after>=1+margin &&
      last+(stops-2)*Math.floor(after)+Math.floor(after-margin)>=end;
  }
  let save:number|null=null;
  if(stops && reaches(1e-6)) {
    let lo=0,hi=burn;
    for(let i=0;i<28;i++) {
      const mid=(lo+hi)/2;
      if(reaches(mid)) lo=mid; else hi=mid;
    }
    save=burn-lo;
  }
  const stretch=latest+1-now;
  return {laps,need,add,stops:Number.isFinite(stops)?stops:null,range,tank,ve,latest,earliest,
    recommended:boxes[0]??null,stints,save,feasible,
    extend:ve && ve.left<stretch?null:Math.max(0,burn-f.litres/stretch),
    next:stints[0]?.fill??null,limited:ve && ve.left<tank?"VE":"FUEL"};
}

// Scoring gaps are cumulative seconds. Only P1 has a meaningful zero.
function raceGap(me:Entry,car:Entry,pace:number) {
  if(!me.class || me.class!==car.class || me.inPits || car.inPits || me.lapsDown!==car.lapsDown) return null;
  const valid=(c:Entry)=>positive(c.gap) || (c.place===1 && c.gap===0);
  if(!valid(me)||!valid(car)) return null;
  const gap=me.gap!-car.gap!;
  if(!gap || Math.abs(gap)>=pace || (me.place-car.place)*gap<=0) return null;
  return gap;
}

// One filter per visible strategy consumer. Hold at most two missing/spiky
// samples, then require a consistent new gap before accepting a discontinuity.
export class BattleFilter {
  private pair="";
  private last:number|null=null;
  private pending:number|null=null;
  private confirmations=0;
  private misses=0;
  reset(){this.pair="";this.last=null;this.confirmations=0;this.pending=null;this.misses=0}
  sample(me:Entry,car:Entry,pace:number) {
    const pair=[me.id,car.id,me.class,car.class].join("/");
    if(pair!==this.pair || me.inPits || car.inPits || me.lapsDown!==car.lapsDown) this.reset();
    this.pair=pair;
    const gap=raceGap(me,car,pace);
    if(gap==null){
      this.pending=null;
      if(++this.misses>2) this.last=null;
      return this.last;
    }
    if(this.last!=null && Math.abs(gap-this.last)>3){
      const stable=this.pending!=null && Math.abs(gap-this.pending)<1;
      this.pending=gap;
      this.confirmations=stable?this.confirmations+1:1;
      if(++this.misses<=2) return this.last;
      if(this.confirmations<3) return null;
      this.last=null;
    }
    this.pending=null;
    this.misses=0;
    this.last=this.last==null?gap:this.last+.5*(gap-this.last);
    return this.last;
  }
}

export function forecast(me:Entry, rivals:Entry[], pace:number, loss:number) {
  // Pit now. Project other cars for the duration of the loss at their last pace.
  const ghosts:{id:number,name:string,gap:number,cross:boolean}[]=[];
  let ahead=0,complete=true;
  for(const c of rivals) {
    const lap=positive(c.last)?c.last:c.best;
    if(c.inPits || c.progress==null || me.progress==null ||
        !Number.isFinite(c.progress-me.progress) || !positive(pace)){complete=false;continue}
    // Physical proximity ignores classification. Use our pace only if the rival has no pace.
    const seconds=positive(lap)?lap:pace;
    if(!positive(lap))complete=false;
    const projected=c.progress-me.progress+loss/seconds;
    const wrapped=projected-Math.round(projected);
    const offset=Number.isInteger(c.completedLaps)&&Number.isInteger(me.completedLaps)
      ? c.completedLaps-me.completedLaps:me.lapsDown-c.lapsDown;
    if(offset+projected>0) ahead++;
    ghosts.push({id:c.id,name:c.name,gap:wrapped*seconds,cross:c.class!==me.class});
  }
  ghosts.sort((a,b)=>a.gap-b.gap);
  const nearby=ghosts.filter(c=>Math.abs(c.gap)<=3);
  return {position:ghosts.length?ahead+1:null,complete,ghosts,
    traffic:nearby.length>=2||nearby.some(c=>c.cross)};
}

export function duel(me:Entry,target:Entry,pace:number,loss:number,o:Options,filter?:BattleFilter) {
  const gap=filter?filter.sample(me,target,pace):raceGap(me,target,pace), rival=positive(target.last)?target.last:target.best;
  if(gap==null || !Number.isFinite(gap) || !positive(rival) || target.inPits) return null;
  const theirStop=o.pitted?0:o.targetLoss;
  const fresh=o.tyres?o.gain:0;
  const under=theirStop+rival+(o.pitted?-o.gain:o.deg)-(loss+pace-fresh+(o.tyres?o.warmup:0));
  const over=theirStop+rival-o.gain+(o.pitted?0:o.warmup)-(loss+pace+o.deg);
  return {gap,under,over,underLead:under-gap,overLead:over-gap,rival};
}

export function compute(r:Race,f:Fuel,o:Options,margin:number,lane:number,filter?:BattleFilter) {
  const me=r.entries.find(c=>c.id===r.driverId);
  const rivals=r.entries.filter(c=>c.id!==r.driverId && c.status<2);
  const choices=me?.class?rivals.filter(c=>c.class===me.class):[];
  const target=o.target==null?choices.filter(c=>c.place<(me?.place??0)).sort((a,b)=>b.place-a.place)[0]
    :choices.find(c=>c.id===o.target);
  const pace=positive(f.cleanPace)?f.cleanPace:r.pace;
  const now=r.distance!=null && r.distance>=0 && r.length>0?r.lap-1+clamp(r.distance/r.length,0,.999999):null;
  const clock=raceClock(r,now??0,pace,o.extra);
  const end=now!=null?clock.end:null;
  const plan=now!=null && end!=null?planStints(now,end,f,margin):null;
  const fill=plan?.next??o.litres;
  const stop=service(o,fill), loss=lane+stop.stationary;
  const rejoin=me && positive(pace)?forecast(me,rivals,pace,loss):null;
  if(!me || !target || !positive(pace)) filter?.reset();
  const battle=me && target && positive(pace)?duel(me,target,pace,loss,o,filter):null;
  const call=me?.inPits?"IN PIT":r.session>=5&&r.session<=8?"QUALIFYING":
    r.session===9?"WARMUP":r.session<5?"PRACTICE":!plan?"NO PLAN":
    plan.range+1e-8<r.lap-now!?"LOW "+plan.limited+" · SAVE NOW":
    !plan.feasible?"CHECK RANGE":
    !plan.stops?"STAY OUT":plan.latest<=r.lap?"BOX NOW · "+plan.limited:
    rejoin?.traffic?"TRAFFIC WARNING":
    plan.stops===1 && plan.save!=null && plan.save<=f.perLap!*.25?"LIFT & COAST":plan.earliest!>r.lap?"HOLD":
    battle && battle.gap>0 && battle.underLead>0 && battle.under>battle.over?"UNDERCUT OPEN":
    battle && battle.over>0 && battle.over>battle.under?"OVERCUT FAVORED":"STAY OUT";
  return {clock,plan,now,end,pace,fill,stop,loss,lane,rejoin,battle,call,choices,target,f,r};
}
