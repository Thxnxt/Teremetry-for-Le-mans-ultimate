import type {Race} from "./types";

const key = "teremety.pit.v1";
export const pit = $state({markers:{} as Record<string,number>, rate:2.5, tyreSeconds:24, litres:30});

function read() {
  try {
    const stored = JSON.parse(localStorage.getItem(key) ?? "{}");
    Object.assign(pit,stored);
  } catch { /* Optional preferences */ }
}
read();
window.addEventListener("storage", e => {if(e.key === key) read()});
export function savePit() {
  if (!(pit.rate>0)) pit.rate=2.5;
  if (!(pit.litres>=0 && pit.litres<=250)) pit.litres=30;
  if (!(pit.tyreSeconds>=0)) pit.tyreSeconds=24;
  localStorage.setItem(key,JSON.stringify(pit));
}
export function trackKey(r:Race) {
  return JSON.stringify([r.track,r.length]);
}
export function pitDistance(r:Race, sample:boolean) {
  const marker = sample ? 5660 : pit.markers[trackKey(r)];
  if (marker == null || r.distance == null || marker < 0 || marker >= r.length) return null;
  return (marker-r.distance+r.length)%r.length;
}
