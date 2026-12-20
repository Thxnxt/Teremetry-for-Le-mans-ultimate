// Mirrors crates/lmu-telemetry/src/frame.rs
export type LinkState = "waiting" | "verifying" | "live" | "mock" | "mismatch";

export interface Tyre {
  tempsC: number[];
  pressureKpa: number | null;
  lifePct: number | null;
  brakeC: number | null;
  flat: boolean;
}

export interface Fuel {
  litres: number;
  capacity: number;
  perLap: number | null;
  lapsLeft: number | null;
  energyPct: number | null;
  energyPerLapPct: number | null;
  energyLapsLeft: number | null;
}

export interface Rival {
  id: number;
  place: number;
  name: string;
  class: string;
  gapS: number;
  lapDelta: number;
  inPits: boolean;
}

export interface Frame {
  speedKmh: number;
  gear: number;
  rpm: number;
  maxRpm: number;
  throttle: number;
  brake: number;
  steering: number;
  steeringDeg: number;
  absActive: boolean;
  tcActive: boolean;
  limiter: boolean;
  delta: number | null;
  tyres: Tyre[];
  fuel: Fuel;
  relative: Rival[];
}

export interface Message {
  state: LinkState;
  detail: string;
  frame: Frame | null;
}

export interface UiState {
  edit: boolean;
  mock: boolean;
  updates_enabled: boolean;
}
