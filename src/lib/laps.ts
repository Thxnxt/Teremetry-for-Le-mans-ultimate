export interface Point {
  distance:number; lapTime:number; speedKph:number; throttle:number; brake:number;
  clutch:number|null; steering:number; gear:number; abs:boolean; tc:boolean; sector:number;
  trackX:number|null; trackZ:number|null;
}
export type Splits=[number|null,number|null,number|null];
export interface Lap {
  version:1; track:string; car:string; class:string; length:number; number:number;
  total:number; sectors:Splits; valid:boolean; source:"Session"|"SessionBest"|"PersonalBest"|"Imported"|"Demo";
  points:Point[];
}
export type Delta=[number,number,Splits,number];
export function stamp(t:number){
  const cs=Math.round(t*100);
  return Math.floor(cs/6000)+":"+String(Math.floor(cs/100)%60).padStart(2,"0")+"."+String(cs%100).padStart(2,"0");
}
export function signed(n:number|null){
  if(n==null)return "—";
  if(Math.abs(n)<.005)return "0.00";
  return (n>0?"+":"")+n.toFixed(2);
}

export function highlights(a:Lap,b:Lap){
  const ranges=[];
  const delta=(i:number)=>b.points[i].lapTime-a.points[i].lapTime;
  const last=a.points.length-1;
  // A rolling 250 m window with non-overlapping selections.
  for(let i=0;i+50<=last;i+=2){
    const end=i+50;
    ranges.push({i,end,change:delta(end)-delta(i)});
  }
  ranges.sort((x,y)=>Math.abs(y.change)-Math.abs(x.change));
  const results=[];
  const blocked=new Uint8Array(last+1);
  for(const r of ranges){
    if(blocked[r.i])continue;
    blocked.fill(1,Math.max(0,r.i-49),r.end);
    const stats=(lap:Lap)=>{
      let min=Infinity,braking:number|null=null;
      for(let i=Math.max(1,r.i-30);i<=r.end;i++){
        const p=lap.points[i];
        if(i>=r.i)min=Math.min(min,p.speedKph);
        if(p.brake>.1 && lap.points[i-1].brake<=.1)braking=p.distance;
      }
      return {min,braking};
    };
    const x=stats(a),y=stats(b);
    results.push({start:a.points[r.i].distance,end:a.points[r.end].distance,change:r.change,
      speed:Math.round(y.min-x.min),brake:x.braking!=null&&y.braking!=null?y.braking-x.braking:null});
    if(results.length===3)break;
  }
  return results;
}
