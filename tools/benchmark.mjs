import {chromium} from "playwright-core";
import assert from "node:assert/strict";
import {preview} from "vite";

const server=await preview({preview:{host:"127.0.0.1",port:4184,strictPort:true}});
let browser;
try {
  browser=await chromium.launch({channel:"msedge",headless:true});
  const page=await browser.newPage({viewport:{width:1290,height:850}});
  page.setDefaultTimeout(5000);
  const errors=[];
  page.on("pageerror",e=>{console.error(e.message);errors.push(e.message)});
  const click=name=>page.getByRole("button",{name,exact:true}).first().click();
  await page.addInitScript(()=>{
    window.framesDrawn=[];
    const clear=CanvasRenderingContext2D.prototype.clearRect;
    CanvasRenderingContext2D.prototype.clearRect=function(...args){
      if(this.canvas.matches(".plot"))window.framesDrawn.push(performance.now());
      return clear.apply(this,args);
    };
  });
  await page.goto("http://127.0.0.1:4184");
  await click("Preview HUD");
  await page.waitForTimeout(1000);
  const cdp=await page.context().newCDPSession(page);
  await cdp.send("DOM.enable");
  await cdp.send("CSS.enable");
  const {root}=await cdp.send("DOM.getDocument");
  const {nodeId}=await cdp.send("DOM.querySelector",{nodeId:root.nodeId,selector:".speed b"});
  console.log(await cdp.send("CSS.getPlatformFontsForNode",{nodeId}));
  assert.equal(await page.locator(".speed b").evaluate(n=>getComputedStyle(n).fontVariantNumeric),"tabular-nums");
  await cdp.send("Performance.enable");
  async function metrics(){
    const {metrics}=await cdp.send("Performance.getMetrics");
    return Object.fromEntries(metrics.map(m=>[m.name,m.value]));
  }
  async function measure(ms){
    const before=await metrics();
    const result=await page.evaluate(async duration=>{
      const start=performance.now();
      window.framesDrawn.length=0;
      await new Promise(resolve=>setTimeout(resolve,duration));
      const elapsed=performance.now()-start;
      const data=window.framesDrawn;
      const gaps=data.slice(1).map((t,i)=>t-data[i]).sort((a,b)=>a-b);
      return {elapsed,count:data.length,hz:data.length*1000/elapsed,median:gaps[Math.floor(gaps.length/2)],
        p95:gaps[Math.floor(gaps.length*.95)],max:gaps.at(-1),over33:gaps.filter(n=>n>=33).length};
    },ms);
    const after=await metrics();
    const cost=k=>(after[k]-before[k])*1000/(after.Timestamp-before.Timestamp);
    return {...result,mainThreadMsPerSec:cost("TaskDuration"),scriptMsPerSec:cost("ScriptDuration")};
  }
  const fast=await measure(60000);
  console.log("Smooth",fast);
  await click("Launcher");
  const toggle=page.getByRole("switch",{name:"Telemetry Inputs"});
  await toggle.click();
  await page.waitForTimeout(100);
  assert.equal((await measure(600)).count,0);
  await toggle.click();
  await click("Settings");
  await page.getByLabel("Refresh Rate").selectOption({label:"30 Hz (Low CPU)"});
  await page.reload();
  await click("Preview HUD");
  await page.waitForTimeout(500);
  const slow=await measure(10000);
  console.log("Low CPU",slow);
  assert.ok(slow.hz>27 && slow.hz<32);
  assert.ok(fast.hz>=58 && fast.hz<61);
  // Exercise the same visibility event that the native shortcut sends.
  await page.addInitScript(()=>{
    window.isTauri=true;
    const callbacks=[], handlers={};
    window.dispatchHud=visible=>handlers["ui-state"]({payload:{
      edit:false,mock:true,hud:visible,panel_hidden:true,updates_enabled:false
    }});
    window.__TAURI_INTERNALS__={
      metadata:{currentWindow:{label:"overlay"}},
      transformCallback:fn=>callbacks.push(fn)-1,
      invoke:async(cmd,args)=>{
        if(cmd==="plugin:event|listen") handlers[args.event]=callbacks[args.handler];
        if(cmd==="get_ui_state")return {edit:false,mock:true,hud:true,panel_hidden:true,updates_enabled:false};
        if(cmd==="plugin:app|version")return "0.4.1";
        return 1;
      }
    };
  });
  await page.reload();
  await page.locator("canvas.plot").waitFor();
  assert.ok((await measure(500)).count>5);
  await page.evaluate(()=>window.dispatchHud(false));
  await page.waitForTimeout(100);
  assert.equal((await measure(500)).count,0);
  await page.evaluate(()=>window.dispatchHud(true));
  assert.ok((await measure(500)).count>5);
  console.log("PASS toggle, persistence and simulated HUD hide/show");
  assert.deepEqual(errors,[]);
} finally {
  await browser?.close();
  await server.close();
}
