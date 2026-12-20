import type {Frame} from "./types";
import {demo} from "./demo";

const seconds = 6;
type Sample = {time:number;throttle:number;brake:number;abs:boolean};
const history: Sample[] = [];
let source: boolean | undefined;
export const trace = $state({gas:"",brake:"",abs:""});

function sample(f:Frame,time:number) {
  return {time, throttle:f.throttle, brake:f.brake, abs:f.absActive};
}

function draw(points:Sample[], now:number) {
  let gas="", brake="", abs="";
  for (const [i,p] of points.entries()) {
    const x = Math.round(270*(1-(now-p.time)/seconds));
    const point = (v:number) => x+","+Math.round(80-78*v);
    const cmd = i===0?"M":"L";
    gas += cmd+point(p.throttle);
    brake += cmd+point(p.brake);
    if(p.abs) abs += (points[i-1]?.abs?"L":"M")+point(p.brake);
  }
  return {gas,brake,abs};
}

function example(now:number) {
  return Array.from({length:180},(_,i)=>sample(demo((i-180)/30).frame,now+(i-180)/30));
}
export const exampleTrace = draw(example(0),0);

export function recordInputs(f:Frame|null, mock:boolean) {
  const now=performance.now()/1000;
  const last=history.at(-1);
  if (!f || source!==mock || (last && now-last.time>0.5)) {
    history.length=0;
    source=mock;
    if (!f) {
      Object.assign(trace,{gas:"",brake:"",abs:""});
      return;
    }
    if (mock) history.push(...example(now));
  } else if (last && now-last.time<0.025) return;
  while(history.length && history[0].time<now-seconds) history.shift();
  history.push(sample(f,now));
  Object.assign(trace,draw(history,now));
}
