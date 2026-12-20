import type { Frame, Race } from "./types";

const capacity = 18_000;
export class History {
  private samples: number[][] = [];
  private cursor = 0;
  private key = "";
  private previous = -Infinity;
  laps: {lap: number; seconds: number}[] = [];
  private lap = 0;
  length = 0;
  track = "";

  get count() { return this.samples.length; }

  record(race: Race, frame: Frame, mock: boolean) {
    const key = JSON.stringify([race.track, race.length, race.driverId, race.session, mock]);
    this.length = race.length;
    this.track = race.track;
    if (key !== this.key || race.elapsed < this.previous - 0.5) {
      this.samples = [];
      this.cursor = 0;
      this.laps = [];
      this.lap = 0;
      this.key = key;
      this.previous = -Infinity;
    }
    if (race.elapsed <= this.previous || race.distance == null) return;
    const values = [race.elapsed,race.lap,race.distance,frame.speedKmh,frame.gear,frame.rpm,
      frame.throttle,frame.brake,frame.steering,frame.fuel.litres,Number(mock)];
    if (!values.every(Number.isFinite)) return;
    this.samples[this.cursor] = values;
    this.cursor = (this.cursor+1) % capacity;
    this.previous = race.elapsed;
    if (this.lap && race.lap === this.lap+1) {
      const last = race.entries.find(c => c.id === race.driverId)?.last;
      if (last) this.laps = [...this.laps.slice(-19), {lap:this.lap, seconds:last}];
    }
    this.lap = race.lap;
  }

  rows() {
    return this.samples.slice(this.cursor).concat(this.samples.slice(0,this.cursor));
  }
}
