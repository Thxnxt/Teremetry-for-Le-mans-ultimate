import type { Race } from "./types";

type Point = [number, number];
export class Circuit {
  private key = "";
  private points = new Map<number, Point>();

  update(race: Race, demo: boolean) {
    const key = JSON.stringify([race.track, race.length, demo]);
    if (key !== this.key) {
      this.key = key;
      this.points.clear();
    }
    const bins = Math.ceil(race.length / 10);
    const cars = race.entries.filter(c => c.position && c.status < 2 && !c.inPits);
    for (const car of cars) {
      if (car.progress == null || !car.position) continue;
      const index = Math.floor(car.progress * bins);
      if (!this.points.has(index) || car.id === race.driverId) this.points.set(index, car.position);
    }
    if (!this.points.size) return null;
    const order = Array.from(this.points.keys()).sort((a,b) => a-b);
    const points = order.map(i => this.points.get(i)!);
    const xs = points.map(p => p[0]), zs = points.map(p => p[1]);
    const minX = Math.min(...xs), maxX = Math.max(...xs);
    const minZ = Math.min(...zs), maxZ = Math.max(...zs);
    const scale = Math.min(236 / Math.max(100, maxX-minX), 146 / Math.max(100, maxZ-minZ));
    const project = ([x,z]: Point) => ({
      x: 125 + (x-(minX+maxX)/2)*scale,
      y: 80 + (z-(minZ+maxZ)/2)*scale
    });
    let path = "";
    let missing = 0;
    for (let i=0; i<order.length; i++) {
      const next = (i+1) % order.length;
      const gap = order[next] - order[i] + (next === 0 ? bins : 0);
      const [x,z] = points[i], [nx,nz] = points[next];
      if (gap > 6 || Math.hypot(nx-x,nz-z) > 75) {
        missing += gap;
        continue;
      }
      const a = project(points[i]), b = project(points[next]);
      path += `M${a.x.toFixed(1)},${a.y.toFixed(1)}L${b.x.toFixed(1)},${b.y.toFixed(1)}`;
    }
    const markers = cars.map(c => ({...project(c.position!), id:c.id, carClass:c.class}));
    markers.sort((a,b) => Number(a.id === race.driverId) - Number(b.id === race.driverId));
    return {path, markers, coverage: Math.floor(100*(bins-missing)/bins)};
  }
}
