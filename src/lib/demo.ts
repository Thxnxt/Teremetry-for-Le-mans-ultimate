import type {Frame, Race} from "./types";

const drivers = ["L. Moretti","A. Müller","J. Martin","M. Silva","You","A. Rossi","R. Keller","T. Laurent","S. Weber"];
const cars = ["Ferrari 499P","Toyota GR010","Porsche 963","BMW M4","Mercedes-AMG","Ferrari 296","Lexus RC F","Aston Martin","Corvette Z06"];

export function demo(t: number) {
  const wave = Math.sin(t * 0.85);
  const distance = (5100 + t * 56) % 5793;
  const entries = drivers.map((name,id) => ({
    name,id,car:cars[id],place:id+1,class:id<3 ? "Hypercar" : "LMGT3",
    gap:id*4.21 + (id ? wave*.3 : 0),lapsDown:0,pits:1,penalties:0,
    inPits:id===6,last:(id<3?96:108)+id*.22,best:(id<3?95:107)+id*.16,
    position:null,progress:((distance+5793+(4-id)*140)%5793)/5793,status:0
  }));
  const mapped = entries.map(car=>{
    const angle = car.progress*Math.PI*2;
    const position:[number,number]=[750*Math.cos(angle),430*Math.sin(angle)-85*Math.sin(3*angle)];
    return {...car,position};
  });
  const race: Race = {
    track:"Monza",session:10,driverId:4,lap:12+Math.floor((5100+t*56)/5793),
    elapsed:t,remaining:2400,pace:108,distance,length:5793,plannedLaps:22-distance/5793,
    flag:"GREEN",contacts:[{right:3,ahead:14*wave,angle:0,class:"LMGT3"}],entries:mapped
  };
  const litres=42.8-(t%100)*.03;
  const frame: Frame = {
    speedKmh:187+77*wave,gear:Math.round(4+2*wave),rpm:6200+1100*wave,maxRpm:8200,
    throttle:Math.max(0,Math.cos(t*.85)*.68+.32),brake:Math.max(0,-Math.cos(t*.85)*.87-.16),
    clutch: Math.max(0,1-12*Math.abs(Math.sin(t*.59))),
    steering:wave*.22,steeringDeg:wave*42,absActive:Math.cos(t*.85)<-.88,tcActive:wave>.68,limiter:false,delta:-.24,
    tyres:[0,1,2,3].map(i=>({
      tempsC:[85+i,91+i,88+i].map(n=>n+wave*2),pressureKpa:179+i,lifePct:91-i,
      brakeC:485+120*wave-i*32,flat:false
    })),
    fuel:{litres,capacity:100,perLap:3.16,lapsLeft:litres/3.16,energyPct:64,energyPerLapPct:4.4,energyLapsLeft:14.5},
    relative:entries.slice(1,8).filter(e=>e.id!==4).map(e=>({...e,
      gapS:(4-e.id)*1.62+wave*.15,lapDelta:e.id===1?1:e.id===7?-1:0
    }))
  };
  return {frame,race};
}
