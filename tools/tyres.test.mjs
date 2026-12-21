import assert from "node:assert/strict";
import test from "node:test";
import {History,analyse,decide,demoStints,thermal,target,corrected,initial,strategyDeg,compound} from "../src/lib/tyres.ts";
import {defaults} from "../src/lib/strategy.ts";
const wheel={lifePct:90,tempsC:[100,95,80],pressureKpa:180,compoundIndex:1};
function sample(t,extra={},w=wheel){
 return {t,lap:1+Math.floor(t/60),time:t%60,flag:"GREEN",pit:false,invalid:false,fuel:60-t*.01,
   tyres:Array(4).fill(w),...extra};
}
test("constant pace after correcting for fuel mass",()=>{
 assert.equal(corrected(99.52,60,40,initial),100);
 assert.equal(corrected(100,60,NaN,initial),null);
});
test("dirty laps, pits and out-laps are excluded, zero and invalid wear cannot project life",()=>{
 const h=new History();
 for(let t=0;t<=480;t++){
   h.add(sample(t,{pit:t>=115&&t<=125,invalid:t===210,flag:t===260?"SC":t===320?"FCY":t===380?"LOCAL YELLOW":"GREEN"},
      {...wheel,lifePct:t%2?NaN:0}));
 }
 const result=analyse(h.stints[0],initial);
 assert.deepEqual(result.rows.map(r=>r.lap),[8]);
 assert.equal(result.limit,undefined);
 assert.equal(result.tyres[0].rate,null);
 assert.equal(decide(result,defaults,25,10).call,"INSUFFICIENT DATA");
});
test("pit refuel vs reset or compound change",()=>{
 for(const [change,count] of [[{},1],[{lifePct:100},2],[{compoundIndex:2},2]]){
   const h=new History();
   h.add(sample(0));h.add(sample(1,{pit:true}));
   h.add(sample(2,{fuel:80},{...wheel,...change}));
   assert.equal(h.stints.length,count);
 }
});
test("surface IMO orientation and legacy optional fields",()=>{
 const v=thermal(wheel,0);
 assert.equal(v[8],-20);assert.equal(v[9],5);
 assert.equal(thermal(wheel,1)[8],20);
 assert.deepEqual(target(wheel,initial),{low:80,high:100,assumed:true});
 assert.equal(target({...wheel,optimalC:93},initial).low,88);
 assert.equal(compound({...wheel,compoundIndex:undefined}),"N/A");
});
test("two demo stints, four-tyre pit rules and three clean lap gate",()=>{
 const h=demoStints();
 assert.equal(h.stints.length,2);
 const s=analyse(h.stints[1],initial);
 assert.ok(s.rows.length>=3);
 assert.equal(s.limit.name,"FL");
 assert.ok(s.avg<analyse(h.stints[0],initial).avg);
 const sim=decide(s,defaults,70,10);
 assert.equal(sim.cost,0);assert.equal(sim.call,"CHANGE TYRES");
 const seq=decide(s,{...defaults,sequential:true},70,10);
 assert.equal(seq.cost,24);assert.equal(seq.call,"DOUBLE STINT");
 assert.equal(strategyDeg(true,s),s.slope);
 assert.equal(strategyDeg(false,s),null);
 assert.equal(strategyDeg(true,analyse({...h.stints[0],laps:h.stints[0].laps.slice(0,2)},initial)),null);
});
test("legacy replay stats remain independent of live history",()=>{
 const live=demoStints(),before=JSON.stringify(live.stints);
 const replay=new History();
 for(let t=0;t<240;t++)replay.add(sample(t,{}, {...wheel,compoundIndex:undefined}));
 assert.equal(analyse(replay.stints[0],initial).tyres[0].stats[3].avg,null);
 assert.equal(JSON.stringify(live.stints),before);
});

test("tyre age includes dirty laps, resets at fit, and drives the gain",()=>{
 const history=demoStints();
 const s=analyse(history.stints[1],initial);
 assert.ok(s.age>s.rows.length);
 assert.equal(decide(s,defaults,70,10).gain,s.slope*s.age*10-defaults.warmup);
 const h=new History();
 h.add(sample(0));h.add(sample(90,{pit:true}));
 h.add(sample(95,{fraction:.6},{...wheel,lifePct:100}));
 assert.equal(h.stints[1].age,0);
 h.add(sample(150,{fraction:.5,invalid:true}));
 assert.ok(Math.abs(h.stints[1].age-.9)<1e-8);
 assert.deepEqual(target({...wheel,optimalC:363.15},initial),target({...wheel,optimalC:90},initial));
 assert.equal(target({...wheel,optimalC:205},initial).assumed,true);
});
