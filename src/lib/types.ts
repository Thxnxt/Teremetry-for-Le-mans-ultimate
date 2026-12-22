// Mirrors crates/lmu-telemetry/src/frame.rs
export type LinkState = "waiting" | "verifying" | "live" | "mock" | "mismatch";

export interface Entry {
  car: string;
  gap: number | null;
  lapsDown: number;
  id: number;
  name: string;
  class: string;
  place: number;
  pits: number;
  penalties: number;
  inPits: boolean;
  last: number | null;
  best: number | null;
  completedLaps: number;
  progress: number | null;
  position: [number, number] | null;
  status: number;
}

export interface Race {
  rawFlags?: {gamePhase:number;yellowFlagState:number;sectorFlag:number[];
    underYellow:number;vehicleFlag:number;countLapFlag:number;lapInvalidated:number|null;inGarageStall:number};
  session: number;
  track: string;
  driverId: number;
  lap: number;
  invalid?:boolean;
  sector?:number;
  lapTime?:number;
  distance: number | null;
  length: number;
  elapsed: number;
  remaining: number | null;
  pace: number | null;
  leaderLaps: number | null;
  leaderLapDist: number | null;
  leaderPace: number | null;
  maxLaps: number | null;
  plannedLaps: number | null;
  flag: string;
  contacts: { right: number; ahead: number; angle: number; class: string }[];
  entries: Entry[];
}

export interface Tyre {
  compoundIndex?:number|null;
  compoundType?:number|null;
  compoundName?:string|null;
  optimalC?:number|null;
  innerC?:number[]|null;
  carcassC?:number|null;
  tempsC: number[];
  pressureKpa: number | null;
  lifePct: number | null;
  brakeC: number | null;
  flat: boolean;
}

export interface Fuel {
  litres: number;
  capacity: number;
  cleanCount: number;
  sessionBurn: number | null;
  cleanPace: number | null;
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
  clutch: number | null;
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
  conflicts?: number;
  duplicate?: boolean;
  edit: boolean;
  mock: boolean;
  hud?: boolean;
  panel_hidden?: boolean;
  updates_enabled: boolean;
}
