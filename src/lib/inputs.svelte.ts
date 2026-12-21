import {probe} from "./profiler";
import type {Frame} from "./types";
import {demoInputs} from "./demo";

export type Input = Pick<Frame,"speedKmh"|"gear"|"throttle"|"brake"|"clutch"|"steeringDeg"|"absActive"|"tcActive">;
export type Packet = [number,number,number,number,number|null,number,boolean,boolean,([number,number,number,number]|null)?];
export const feed = $state({active:false, mock:false, consumers:0, epoch:performance.now()});
let live:Input|null = null;
export function receive(packet:Packet|null) {
  if (!packet) { live=null; return; }
  const [speedKmh,gear,throttle,brake,clutch,steeringDeg,absActive,tcActive]=packet;
  live={speedKmh,gear,throttle,brake,clutch,steeringDeg,absActive,tcActive};
}

// Keep at most 6 seconds plus a left-edge sample. No reactive graph data.
const capacity=384;
export function animate(canvas:HTMLCanvasElement, hz:number, mock:boolean, epoch:number,
                        initial:Input, paint:(v:Input)=>void) {
  const ctx=canvas.getContext("2d");
  if (!ctx) return;
  const times=new Float64Array(capacity);
  const gas=new Float32Array(capacity), brake=new Float32Array(capacity);
  const abs=new Uint8Array(capacity);
  let head=0, size=0, request=0, due=0, last=0;
  const step=1000/hz;
  const dpr=Math.min(2,window.devicePixelRatio);
  canvas.width=Math.round(270*dpr);
  canvas.height=Math.round(82*dpr);
  ctx.scale(canvas.width/270,canvas.height/82);
  ctx.lineWidth=2;
  ctx.lineJoin="round";
  function add(t:number,v:Input) {
    times[head]=t;
    gas[head]=v.throttle;
    brake[head]=v.brake;
    abs[head]=Number(v.absActive);
    head=(head+1)%capacity;
    size=Math.min(size+1,capacity);
  }
  function line(c:CanvasRenderingContext2D,t:number,data:Float32Array,color:string,onlyAbs=false) {
    c.beginPath();
    let pen=false;
    for(let k=size;k>0;k--) {
      const i=(head+capacity-k)%capacity;
      if(onlyAbs && !abs[i]) {pen=false;continue;}
      const x=270-(t-times[i])*.045, y=80-data[i]*78;
      if(pen) c.lineTo(x,y);
      else c.moveTo(x,y);
      pen=true;
    }
    c.strokeStyle=color;
    c.stroke();
  }
  function frame(t:number) {
    request=requestAnimationFrame(frame);
    if(t<due-1) return;
    const start=probe?performance.now():0;
    if(!last || t-last>500) {
      size=0;
      due=t;
      if(mock) for(let i=6*hz;i>0;i--) add(t-i*step,demoInputs((t-i*step-epoch)/1000));
    }
    due+=step;
    if(due<=t) due=t+step;
    last=t;
    const v=mock?demoInputs((t-epoch)/1000):live;
    if(!v) return;
    add(t,v);
    while(size>1 && times[(head+capacity-size+1)%capacity]<t-6000) size--;
    const canvasStart=probe?performance.now():0;
    ctx!.clearRect(0,0,270,82);
    line(ctx!,t,gas,"#26e762");
    line(ctx!,t,brake,"#ff384b");
    line(ctx!,t,brake,"#ffbe39",true);
    probe?.draw(start,canvasStart);
    paint(v);
  }
  paint(initial);
  request=requestAnimationFrame(frame);
  return ()=>{cancelAnimationFrame(request);probe?.pause()};
}
