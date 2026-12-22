import test from "node:test";
import assert from "node:assert/strict";
import {markGarageReturn,reviewLegacy,traceLaps,AutoSession,locate,Markers,mayStart,writesLive,difference,pack,unpack,extract} from "../src/lib/session.ts";
const k=(t,props={})=>({t,lap:1,time:t/1000,state:"live",distance:t/10,events:[],point:[180,4,.2,0,null,0,false,true],flag:"GREEN",position:5,fuel:14,pit:false,...props});
const race={session:10,length:5000,entries:[]};
test("Compact packets and binary seek preserve pedal samples and null clutch",()=>{
 const p=k(0).point;
 assert.deepEqual(unpack(pack(25,p)),p);
 assert.equal(locate([k(0),k(500),k(1000)],999),1);
});
test("Connection transitions, yellow, cut, position and lap markers",()=>{
 const m=new Markers();
 m.observe(k(0,{state:"waiting"}),null,null);
 const start=k(500,{distance:4995});
 m.observe(start,race,105);
 assert.deepEqual(start.events,["waiting → live"]);
 const end=k(1000,{lap:2,invalid:true,position:4,flag:"FULL YELLOW"});
 m.observe(end,race,105);
 assert.deepEqual(end.events,["Lap Completed","Invalid / Cut Track","FULL YELLOW"]);
 const drop=k(1500,{state:"not found"});
 m.observe(drop,null,null);
 assert.deepEqual(drop.events,["live → not found"]);
});
test("Compare entry prediction to pit exit and settled undercut, reject nonfinite differences",()=>{
 const m=new Markers();
 const cars=[{id:3,class:"GT",gap:4,pits:1,lapsDown:0},{id:4,class:"GT",gap:2,pits:1,lapsDown:0}];
 const r={...race,driverId:3,entries:cars};
 m.observe(k(0,{prediction:{box:2,fill:18,loss:45,under:1,target:4,gap:2}}),r,100);
 const enter=k(500,{pit:true});m.observe(enter,r,100);
 assert.ok(enter.events.includes("Pit In"));
 const exit=k(50000,{distance:500,fuel:34});m.observe(exit,r,100);
 assert.equal(exit.diff.loss,-5);
 assert.equal(exit.diff.fill,2);
 cars[1].pits++;cars[1].gap=5;
 const settled=k(50500);m.observe(settled,r,100);
 assert.equal(settled.actual.under,3);
 assert.equal(settled.diff.under,2);
 assert.equal(difference({loss:Infinity},{loss:20}).loss,null);
});
test("Replay isolates recording and reconstructs imported laps without modifying reference data",()=>{
 assert.equal(mayStart(true,false),false);
 assert.equal(mayStart(false,true),false);
 assert.equal(writesLive(true,"LMU_Live"),false);
 const keys=Array.from({length:100},(_,i)=>k(500*i));
 keys.push(k(50000,{lap:2,time:0,distance:0}));
 const meta={length:5000,source:"PersonalBest"};
 const out=extract(meta,keys);
 assert.equal(out[0].source,"Imported");
 assert.equal(meta.source,"PersonalBest");
 assert.equal(out[0].points.length,1001);
 assert.equal(out[0].total,50);
});

test("High-rate trail brake is preserved between 2 Hz snapshots and wraps without mixing laps",async()=>{
 const keys=Array.from({length:100},(_,i)=>k(i*500));
 keys.push(k(50000,{lap:2,time:0,distance:0}));
 const meta={length:5000,inputFormat:2};
 for(const hz of [30,60]){
   const packets=Array.from({length:50*hz+1},(_,i)=>{
     const t=1000*i/hz, wrap=t>=50000;
     const brake=t>=10200 && t<10400?(10400-t)/200:0;
     return pack(t,[100,3,0,brake,null,0,false,false,[wrap?0:t/10,wrap?2:1,wrap?0:t/1000,1]]);
   });
   const [lap]=await traceLaps(meta,keys,async first=>packets.filter(p=>p[0]>=first*500&&p[0]<(first+96)*500));
   assert.equal(lap.total,50);
   assert.equal(lap.points[204].brake,1);
   assert.ok(Math.abs(lap.points[206].brake-.5)<.003);
   assert.equal(lap.points.at(-1).distance,5000);
 }
 const [legacy]=await traceLaps({length:5000},keys,async()=>assert.fail("legacy must skip trace IPC"));
 assert.equal(legacy.points[204].brake,0);
 assert.deepEqual(await traceLaps(meta,keys,async()=>[[0,800,3,0,250,-1,0,0]]),[legacy]);
});
test("Only matched on-track rivals can produce overtakes at either side of a position swap",()=>{
 for(const scenario of ["track","rival-in","rival-out","me-in","me-out","unmatched","stops"]){
   const m=new Markers();
   for(const step of [0,1]){
     const mine=scenario===(step?"me-in":"me-out"),theirs=scenario===(step?"rival-in":"rival-out");
     const key=k(step*500,{position:5-step,pit:mine});
     const cars=[{id:1,place:5-step,inPits:mine,pits:0,status:0},
      {id:scenario==="unmatched"&&step?3:2,place:4+step,inPits:theirs,pits:scenario==="stops"?step:0,status:0}];
     m.observe(key,{...race,driverId:1,entries:cars},105);
     if(step)assert.equal(key.events.includes("Overtake"),scenario==="track",scenario);
   }
 }
});
test("Auto session tolerates transient drops, expires after 20s, splits on restart, track, session and car",()=>{
 const r={track:"Monza",session:10,length:5793,driverId:4,elapsed:45,entries:[{id:4,car:"AMG",class:"GT"}]};
 const auto=new AutoSession();
 auto.begin(r,0);
 assert.equal(auto.ended(null,19000),false);
 assert.equal(auto.ended(r,19500),false);
 assert.equal(auto.ended(null,39499),false);
 assert.equal(auto.ended(null,39500),true);
 for(const diff of [{session:11},{track:"Spa"},{elapsed:1},{entries:[{...r.entries[0],car:"BMW"}]}]){
   auto.begin(r,0);
   assert.equal(auto.ended({...r,...diff},500),true);
   auto.begin({...r,...diff},501);
   assert.equal(auto.ended({...r,...diff},1001),false);
 }
});
test("Spa qualifying ranks, valid crossing, garage return and old markers",()=>{
 const m=new Markers(), r={...race,session:5,length:6981.6};
 const a=k(180074,{lap:2,distance:6977,position:18});
 const b=k(180574,{lap:3,distance:27,position:12});
 m.observe(a,r,147);m.observe(b,r,147);
 assert.deepEqual(b.events,["Lap Completed","Position Improved"]);
 const c=k(471648,{lap:5,distance:161,position:1,fuel:68.17,flag:"FINISHED"});
 const d=k(472148,{lap:6,distance:-12,position:1,fuel:84,pit:true,invalid:true,flag:"FINISHED",point:[0]});
 m.observe(c,r,147);m.observe(d,r,147);
 assert.deepEqual(d.events,["Garage Return"]);
 assert.equal(d.actual,undefined);
 const legacy=[a,{...b,flag:"LOCAL YELLOW",events:["Lap Completed","Overtake"]},c,
    {...d,events:["Lap Completed","Invalid / Cut Track","Pit In"]}];
 reviewLegacy(legacy,5,r.length);
 assert.deepEqual(legacy[1].events,b.events);
 assert.equal(legacy[1].flag,"LOCAL YELLOW");
 assert.deepEqual(legacy[3].events,["Garage Return"]);
});
const stallRace = inGarageStall => ({...race,rawFlags:{inGarageStall}});

test("entering a garage stall after Pit In emits both events once",()=>{
 const m=new Markers();
 m.observe(k(0),stallRace(0),100);
 const pit=k(500,{pit:true});
 m.observe(pit,stallRace(0),100);
 const garage=k(1000,{pit:true});
 m.observe(garage,stallRace(1),100);
 const parked=k(1500,{pit:true});
 m.observe(parked,stallRace(1),100);
 assert.deepEqual([pit.events,garage.events,parked.events],[["Pit In"],["Garage Return"],[]]);
});

test("direct garage warp suppresses pit entry and lap completion",()=>{
 const m=new Markers();
 m.observe(k(0,{distance:4995}),stallRace(0),100);
 const garage=k(500,{lap:2,distance:5,pit:true,invalid:true});
 m.observe(garage,stallRace(1),100);
 assert.deepEqual(garage.events,["Garage Return"]);
 markGarageReturn(k(0),garage,0,1);
 assert.deepEqual(garage.events,["Garage Return"]);
});

test("recording starts inside a garage stall without a return event",()=>{
 const m=new Markers();
 const parked=k(0,{pit:true});
 const stillParked=k(500,{pit:true});
 m.observe(parked,stallRace(1),100);
 m.observe(stillParked,stallRace(1),100);
 assert.deepEqual([parked.events,stillParked.events],[["live"],[]]);
});
