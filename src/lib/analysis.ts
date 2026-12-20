import type { History } from "./history";

export function snapshot(history: History) {
  const groups = new Map<number, number[][]>();
  for (const row of history.rows()) {
    const lap = row[1];
    if (row[2] < 0 || row[2] > history.length) continue;
    if (!groups.has(lap)) groups.set(lap, []);
    groups.get(lap)!.push(row);
  }
  const times = new Map(history.laps.map(item => [item.lap,item.seconds]));
  const laps = Array.from(groups, ([lap, rows]) => {
    const seconds = times.get(lap);
    const complete = !!seconds && rows[0][2] < 60 && rows[rows.length-1][2] > history.length-60
      && rows.every((row,i) => i === 0 || connected(rows[i-1],row));
    return {lap, rows, seconds, complete};
  }).filter(item => item.rows.length >= 2);
  return { laps, length:history.length, track:history.track };
}

function connected(a: number[], b: number[]) {
  return b[0]-a[0] <= 1 && b[2] >= a[2] && b[2]-a[2] <= 100;
}

export function trace(rows: number[][], length: number, column: number, maximum: number) {
  return rows.map((row,i) => {
    const command = i && connected(rows[i-1],row) ? "L" : "M";
    const x = row[2] / length * 500;
    const y = 54 - 52 * row[column] / maximum;
    return command + x.toFixed(1) + "," + y.toFixed(1);
  }).join("");
}

export function brakeStarts(rows: number[][]) {
  const starts: number[] = [];
  let armed = false;
  for (const [i,row] of rows.entries()) {
    if (i && !connected(rows[i-1],row)) armed = false;
    if (row[7] < 0.05) armed = true;
    if (armed && row[7] >= 0.2) {
      starts.push(Math.round(row[2]));
      armed = false;
    }
  }
  return starts;
}
