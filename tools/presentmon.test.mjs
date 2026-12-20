import {test} from "node:test";
import assert from "node:assert/strict";
import {parsePresentMon} from "../src/lib/presentmon.ts";

test("FPS is reciprocal mean time, lows use slowest 1% and 0.1%",()=>{
  const p=parsePresentMon('\uFEFFApplication,MsBetweenPresents\n'+'"LMU.exe",10\n'.repeat(990)+'LMU.exe,20\n'.repeat(9)+'LMU.exe,100');
  assert.equal(p.averageFps,1000000/10180);
  assert.equal(p.low1,10000/280);
  assert.equal(p.low01,10);
  assert.equal(p.p95Ms,10);
  assert.equal(p.p99Ms,10);
});
test("localized header, ignored missing data, invalid or mixed CSV",()=>{
  const p=parsePresentMon("ProcessID;Frame Time (ms)\n11;16,0\n11;NA");
  assert.equal(p.averageFps,62.5);
  assert.equal(p.rejected,1);
  assert.throws(()=>parsePresentMon("CPUStartTime,GPUBusy\n0,1"),/header/);
  assert.throws(()=>parsePresentMon("ProcessID,FrameTime\n1,10\n2,20"),/Multiple/);
  assert.throws(()=>parsePresentMon("FrameTime\n-1\n0\nNA"),/No valid/);
});
