import test from 'node:test';
import assert from 'node:assert/strict';
import {BattleFilter,raceClock,defaults,service,planStints,finishLine,forecast,duel,compute} from '../src/lib/strategy.ts';
const f={litres:30,capacity:60,perLap:3,energyPct:null,energyPerLapPct:null};
const race={session:10,flag:"GREEN",remaining:201,maxLaps:null};
const me={id:1,class:'GT',gap:4,progress:.53,completedLaps:5,lapsDown:0,place:2,last:100,status:0};
const target={...me,id:2,gap:2,progress:.55,place:1};
test('Timed, leader offset, lap cap, fuel margin',()=>{
  assert.equal(finishLine(race,10.5,100,false),13);
  assert.equal(finishLine(race,10.5,100,true),14);
  assert.equal(finishLine({...race,maxLaps:12},10.5,100,true),12);
  assert.equal(finishLine({...race,remaining:null,maxLaps:30},10.5,null,true),30);
  assert.equal(planStints(10.5,30,f,.5).need,60);
  assert.equal(planStints(10.5,30,f,1).need,61.5);
});
test('GTE sequential and simultaneous service',()=>{
  assert.equal(service(defaults,30).stationary,24);
  assert.equal(service({...defaults,sequential:true,buffer:2},30).stationary,38);
  assert.equal(service({...defaults,tyres:2},10).stationary,12);
  assert.equal(service({...defaults,tyres:0},10).stationary,4);
});
test('Discrete windows balance stints instead of a late splash',()=>{
  const p=planStints(10,41,f,0);
  assert.deepEqual([p.earliest,p.recommended,p.latest],[11,20,20]);
  assert.deepEqual(p.stints.map(s=>s.fill),[33,30,0]);
  assert.ok(Math.abs(p.save-(3-60/21))<1e-6);
  assert.equal(planStints(10,20,f,0).stops,0);
  assert.equal(planStints(10,21,{...f,litres:1},0).feasible,false);
});
test('VE limits both range and saving, missing VE uses fuel only',()=>{
  assert.equal(planStints(0,10,f,0).range,10);
  const p=planStints(0,10,{...f,energyPct:40,energyPerLapPct:5},0);
  assert.equal(p.range,8);
  assert.equal(p.save,null);
  assert.equal(p.stops,1);
  assert.equal(planStints(0,20,{...f,perLap:null},1),null);
});
test('Positive net is time gained, already pitted never pays twice',()=>{
  const o={...defaults,gain:2,deg:1};
  const b=duel(me,target,100,46,o);
  assert.deepEqual([b.under,b.over,b.underLead,b.overLead],[3,-3,1,-5]);
  assert.equal(duel(me,target,100,46,{...o,pitted:true}).over,-49);
  assert.equal(duel(me,target,100,46,{...o,warmup:5}).over,2);
  assert.equal(duel(me,{...target,gap:null},100,46,o),null);
});
test('Sorted ghost gaps, cross-class traffic, missing data',()=>{
  const h={...target,id:3,progress:.03,gap:54,class:"HYP",last:90};
  const r=forecast(me,[target,h],100,46);
  assert.equal(r.position,3);
  assert.equal(r.ghosts[0].id,3);
  assert.equal(r.traffic,true);
  const d=compute({...race,entries:[me],driverId:1,distance:null},f,defaults,1,22);
  assert.equal(d.plan,null);
  assert.equal(d.battle,null);
  assert.equal(d.rejoin,null);
});

test('Timed fuel deficit, lap offset, target selection and emergency priorities',()=>{
  const r={...race,entries:[target,me],driverId:1,lap:3,distance:0,length:5000,pace:100,remaining:999};
  const fuel={...f,litres:27.6};
  const d=compute(r,fuel,defaults,0,22);
  assert.equal(d.target.id,2);
  assert.equal(d.call,'LIFT & COAST');
  assert.ok(Math.abs(d.plan.save-.24)<1e-6);
  assert.equal(compute(r,fuel,{...defaults,extra:true},1,22).plan.need,36);
  assert.match(compute(r,{...f,litres:4},defaults,1,22).call,/BOX NOW/);
  assert.equal(compute(r,f,{...defaults,target:999},1,22).battle,null);
});
test('Feasible plans conserve fuel, stay in capacity and obey the window',()=>{
  for(let length=4;length<=90;length+=3) for(const margin of [0,.5,1,1.5]) {
    const p=planStints(2.25,length,{...f,litres:23},margin);
    assert.ok(p.feasible);
    if(!p.stops) continue;
    assert.ok(p.earliest<=p.recommended && p.recommended<=p.latest);
    assert.ok(p.stints.every(s=>s.left+s.fill<=f.capacity+1e-8 && s.initial>=(s.line-s.start)*3-1e-8));
    assert.ok(Math.abs(p.stints.reduce((sum,s)=>sum+s.fill,0)-p.add)<1e-8);
  }
});

const multiclass={...race,remaining:80,length:5000,leaderLaps:13,leaderLapDist:2500,leaderPace:90};
test('Overall Hypercar flag at 135s, LMGT3 five laps back finishes at next crossing',()=>{
  const clock=raceClock(multiclass,8.1,110,false);
  assert.equal(clock.seconds,135);
  assert.equal(clock.end,10);
  assert.equal(clock.source,"Overall leader");
  assert.equal(finishLine(multiclass,8.1,110,true),11);
  assert.equal(finishLine({...multiclass,remaining:45},8.1,110,false),9);
  const d=compute({...multiclass,entries:[me],driverId:1,lap:9,distance:500,pace:110},f,defaults,1,22);
  assert.ok(Math.abs(d.plan.need-8.7)<1e-8);
});
test('Absent or invalid leader telemetry falls back explicitly, missing own pace yields no timed plan',()=>{
  for(const bad of [{leaderPace:null},{leaderPace:NaN},{leaderLaps:null},{leaderLapDist:-1},{leaderPace:0}]){
    const clock=raceClock({...multiclass,...bad},8.1,110,false);
    assert.equal(clock.source,'Fallback · own pace');
    assert.equal(clock.end,9);
  }
  assert.equal(finishLine(multiclass,8.1,null,false),null);
});
test('Traffic wraps across the line despite lapped classification and missing or reset race gaps',()=>{
  for(const gap of [0,null,400]){
    const car={...target,progress:.01,completedLaps:3,lapsDown:2,gap,class:'Hypercar',last:90};
    const result=forecast({...me,progress:.99},[car],110,0);
    assert.equal(result.traffic,true);
    assert.equal(result.position,1);
    assert.ok(Math.abs(result.ghosts[0].gap-1.8)<1e-8);
    assert.equal(duel(me,car,110,30,defaults),null);
  }
  const r=forecast({...me,progress:.01},[{...target,progress:.99,completedLaps:4}],100,0);
  assert.ok(Math.abs(r.ghosts[0].gap+2)<1e-8);
});
test('Battle filter holds a scoring spike and reset briefly, then expires and isolates new targets',()=>{
  const filter=new BattleFilter();
  const player={...me,place:6,progress:.99};
  const c={...target,place:5,progress:.01,completedLaps:6};
  const read=(m,t=c)=>duel({...player,gap:m},t,100,46,defaults,filter)?.gap??null;
  assert.equal(read(4),2);
  assert.equal(read(80),2);
  assert.equal(read(4.2),2.1);
  assert.equal(read(4,{...c,gap:0}),2.1);
  assert.equal(read(null),2.1);
  assert.equal(read(null),null);
  assert.equal(read(4),2);
  assert.equal(read(null,{...c,id:3}),null);
  assert.equal(read(4,{...c,lapsDown:2}),null);
  assert.equal(read(4,{...c,class:'Hypercar'}),null);
  assert.equal(read(4,{...c,place:1,gap:0}),4);
});
test("session call distinguishes qualifying and practice from incomplete race plans",()=>{
 for(const [session,call] of [[1,"PRACTICE"],[5,"QUALIFYING"],[9,"WARMUP"],[10,"NO PLAN"]]){
   const result=compute({...race,session,entries:[me],driverId:1,distance:0,lap:2,length:5000,pace:100},
     {...f,perLap:null},defaults,1,22);
   assert.equal(result.call,call);
 }
});
