import { Gauge, Activity, Fuel, ListOrdered, ArrowUpDown, Disc3, Timer } from "@lucide/svelte";
export const catalog = [
  {id:"inputs", title:"Telemetry Inputs", icon:Activity},
  {id:"fuel", title:"Fuel Calculator", icon:Fuel},
  {id:"standings", title:"Leaderboard", icon:ListOrdered},
  {id:"relative", title:"Relative", icon:ArrowUpDown},
  {id:"tyres", title:"Tyre & Brake Temps", icon:Disc3},
  {id:"pit", title:"Pit Countdown", icon:Timer},
  {id:"liveDelta", title:"Live Delta", icon:Gauge},
] as const;
export type PanelId = typeof catalog[number]["id"];
