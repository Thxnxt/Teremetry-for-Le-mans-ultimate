import test from "node:test";
import assert from "node:assert/strict";
import {fmt} from "../src/lib/report.ts";
test("report formatting keeps integers and sub-ms precision",()=>{
  assert.equal(fmt(0),"0");
  assert.equal(fmt(60),"60");
  assert.equal(fmt(16.666),"16.67");
  assert.equal(fmt(0.0003),"0.000300");
  assert.equal(fmt(NaN),"N/A");
});
