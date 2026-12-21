import type {Lap,Point,Delta,Splits} from "./laps";
import type {Frame, Race} from "./types";

const drivers = ["L. Moretti","A. Müller","J. Martin","M. Silva","You","A. Rossi","R. Keller","T. Laurent","S. Weber"];
const cars = ["Ferrari 499P","Toyota GR010","Porsche 963","BMW M4","Mercedes-AMG","Ferrari 296","Lexus RC F","Aston Martin","Corvette Z06"];

export function demo(t: number, scenario='A') {
  const wave = Math.sin(t * 0.85);
  const current=demoPoint(t);
  const distance=current.distance;
  const timed=scenario==="B", fraction=distance/5793;
  const gaps=timed?[0,8,16,20,22,33,47,87,90]:[0,8,16,20,22,33,47,73,74.5];
  const entries = drivers.map((name,id) => ({
    name,id,car:id===7?cars[0]:id===8?cars[1]:cars[id],place:id+1,class:(id<3||id>=7) ? "Hypercar" : "LMGT3",
    gap:gaps[id]+(id===3?wave*.17:0),lapsDown:0,pits:1,penalties:0,
    inPits:false,last:id>=7?96+id*.1:id===3?107.6:(id<3?96:108)+id*.22,best:(id<3||id>=7?95:107)+id*.16,
    completedLaps:current.number-1+Math.floor(fraction+(22-gaps[id])/107.2),
    position:null,progress:(fraction+1+(22-gaps[id])/107.2)%1,status:0
  }));
  const mapped = entries.map(car=>{
    const angle = car.progress*Math.PI*2;
    const position:[number,number]=[750*Math.cos(angle),430*Math.sin(angle)-85*Math.sin(3*angle)];
    return {...car,position};
  });
  const race: Race = {
    track:"Monza",session:10,driverId:4,lap:current.number,sector:current.sector,lapTime:current.time,
    leaderLaps:entries[0].completedLaps,leaderLapDist:entries[0].progress*5793,leaderPace:96,
    elapsed:t,remaining:timed?(9.05-fraction)*107.2:null,pace:107.2,distance,length:5793,
    maxLaps:timed?null:current.number+16,plannedLaps:(timed?10:17)-fraction,
    flag:"GREEN",contacts:[{right:3,ahead:14*wave,angle:0,class:"LMGT3"}],entries:mapped
  };
  const litres=((timed?9.2:12)-fraction)*3.16;
  const frame: Frame = {
    ...demoInputs(t),rpm:6200+1100*wave,maxRpm:8200,steering:current.steering/270,limiter:false,delta:current.delta,
    tyres:[0,1,2,3].map(i=>({
      tempsC:[85+i,91+i,88+i].map(n=>n+wave*2),pressureKpa:179+i,lifePct:91-i,
      brakeC:485+120*wave-i*32,flat:false
    })),
    fuel:{litres,capacity:100,perLap:3.16,lapsLeft:litres/3.16,sessionBurn:3.22,cleanCount:8,cleanPace:107.2,energyPct:null,energyPerLapPct:null,energyLapsLeft:null},
    relative:entries.slice(1,8).filter(e=>e.id!==4).map(e=>({...e,
      gapS:22-e.gap,lapDelta:0
    }))
  };
  return {frame,race};
}


const length=5793;
const clamp=(v:number)=>Math.max(0,Math.min(1,v));
// Apex, approach length, exit length, minimum speed, turn direction.
const turns=[
  [780,220,430,82,1],[1980,190,330,108,-1],[2520,135,230,153,1],
  [2830,95,370,164,1],[3890,205,480,128,-1],[5050,210,570,148,1]
];
function makeLap(number:number,total:number):Lap{
  const points:Point[]=[];
  let elapsed=0;
  for(let i=0;i<=Math.ceil(length/5);i++){
    const distance=Math.min(length,i*5);
    let speedKph=279,brake=0,throttle=1,steering=0;
    for(const [apex,approach,exit,minimum,sign] of turns){
      const early=number===2 && (apex===780 || apex===3890)?24:0;
      const dx=distance-apex;
      const span=dx<0 ? approach+early : exit*(number===3 ? .91 : 1);
      if(Math.abs(dx)>=span)continue;
      const ratio=Math.abs(dx)/span;
      const apexSpeed=minimum+(number===2?(apex===780?-7:apex===1980?9:0):number===3?3:0);
      const speed=apexSpeed+(279-apexSpeed)*Math.sin(ratio*Math.PI/2);
      if(speed>=speedKph)continue;
      speedKph=speed;
      const progress=1-ratio;
      steering=sign*(225-minimum)*progress**2;
      brake=dx<0?clamp(progress*7)*clamp(ratio*1.8):0;
      throttle=dx<0?clamp(1-progress*12):clamp(ratio*2.3);
    }
    const previous=points[i-1];
    if(previous)elapsed+=(distance-previous.distance)*7.2/(speedKph+previous.speedKph);
    const gear=Math.min(6,Math.max(1,Math.floor(speedKph/44)));
    points.push({distance,speedKph,lapTime:elapsed,throttle,brake,steering,gear,
      clutch:previous && previous.gear!==gear ? .45 : 0,abs:brake>.92,tc:throttle>.6&&speedKph<180,sector:distance<2100?1:distance<4050?2:3,trackX:null,trackZ:null});
  }
  for(const p of points){p.lapTime*=total/elapsed;p.speedKph*=elapsed/total}
  const a=points[420].lapTime,b=points[810].lapTime;
  return {version:1,track:"Monza",car:"Mercedes-AMG",class:"LMGT3",length,number,total,valid:true,
    source:"Demo",sectors:[a,b-a,total-b],points};
}
export const demoLaps=[makeLap(1,107.20),makeLap(2,107.65),makeLap(3,107.02)];
export function demoPoint(t:number){
  const period=demoLaps[1].total+demoLaps[2].total;
  const clock=((t+8)%period+period)%period;
  const lap=clock<demoLaps[1].total?demoLaps[1]:demoLaps[2];
  const time=clock-(lap.number===2?0:demoLaps[1].total);
  const pts=lap.points;
  let i=0,end=pts.length-1;
  while(end-i>1){
    const mid=(i+end)>>1;
    if(pts[mid].lapTime<=time)i=mid;else end=mid;
  }
  const a=pts[i],b=pts[i+1],w=(time-a.lapTime)/(b.lapTime-a.lapTime);
  const mix=(x:number,y:number)=>x+(y-x)*w;
  const ref=demoLaps[0].points;
  return {number:lap.number,i,w,time,sector:a.sector,distance:mix(a.distance,b.distance),speedKmh:mix(a.speedKph,b.speedKph),
    throttle:mix(a.throttle,b.throttle),brake:mix(a.brake,b.brake),gear:a.gear,steering:mix(a.steering,b.steering),
    clutch:mix(a.clutch??0,b.clutch??0),absActive:a.abs,tcActive:a.tc,delta:time-mix(ref[i].lapTime,ref[i+1].lapTime)};
}
export function demoInputs(t:number){
  const p=demoPoint(t);
  return {speedKmh:p.speedKmh,gear:p.gear,throttle:p.throttle,brake:p.brake,steeringDeg:p.steering,
    clutch:p.clutch,absActive:p.absActive,tcActive:p.tcActive};
}
export function demoDelta(t:number,reference:Lap):Delta{
  const p=demoPoint(t),lap=demoLaps[p.number-1],ref=reference.points;
  const delta=p.time-ref[p.i].lapTime-(ref[p.i+1].lapTime-ref[p.i].lapTime)*p.w;
  const sectors:Splits=[null,null,null];
  let previous=0;
  for(let k=0;k<p.sector-1;k++){
    const split=lap.sectors[k]!-reference.sectors[k]!;
    sectors[k]=split;
    previous+=split;
  }
  sectors[p.sector-1]=delta-previous;
  const at=Math.max(0,p.i-8);
  return [delta,reference.total+delta,sectors,delta-(lap.points[at].lapTime-ref[at].lapTime)];
}
