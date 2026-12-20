import type { Race, Fuel } from "./types";

export function time(value: number | null, precise = false) {
  if (value == null || !Number.isFinite(value)) return "—";
  const units = Math.floor(value * 1000);
  const seconds = Math.floor(units / 1000);
  const minutes = Math.floor(seconds / 60);
  const base = minutes + ":" + String(seconds % 60).padStart(2, "0");
  return precise ? base + "." + String(units % 1000).padStart(3, "0") : base;
}

export function overlap(race: Race | null) {
  let left = false, right = false;
  for (const car of race?.contacts ?? []) {
    if (Math.abs(car.ahead) > 5.5 || Math.abs(car.right) > 6) continue;
    if (car.right < -0.5) left = true;
    if (car.right > 0.5) right = true;
  }
  if (left && right) return "BOTH";
  return left ? "LEFT" : right ? "RIGHT" : "";
}

export function strategy(laps: number | null, fuel: Fuel | undefined, reserve: number) {
  if (!fuel) return null;
  const range = Math.min(fuel.lapsLeft ?? Infinity, fuel.energyLapsLeft ?? Infinity);
  if (laps == null || laps <= 0 || !fuel.perLap) return { range, need: null, add: null, save: null, stops: null };
  const need = (laps + reserve) * fuel.perLap;
  const add = Math.max(0, need - fuel.litres);
  const save = Math.max(0, add / laps);
  const stops = fuel.capacity > 0 ? Math.ceil(add / fuel.capacity) : null;
  return { range, need, add, save, stops };
}
