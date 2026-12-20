// Compare the surrounding text and the position of each display equation.
// The same engine-independent JSONL drives the Rust page probe.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const face=new Uint8Array(readFileSync(new URL('../../apps/web/public/fonts/Lora-Regular.ttf',import.meta.url)));
for(const family of ['Lora','EB Garamond','Open Sans']){
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,face);
}
const pt=value=>({value,unit:'pt'});
const px=n=>Math.round(n*100);
const cases=readFileSync(0,'utf8').trim().split('\n').filter(Boolean).map(line=>JSON.parse(line));
await p.initMathEngine();
for(const c of cases){
  const {tex,display=false}=c;
  const config=c.config??{page:{width:pt(300),height:pt(400),margins:{top:pt(24),bottom:pt(24),left:pt(24),right:pt(24)}},
    locale:'en-us',layout:{layoutType:'single'}};
  const markdown=c.markdown??(display?'Before.\n\n$$\n'+tex+'\n$$\n\nAfter.':'Before $'+tex+'$ after.');
  const start=performance.now();
  const doc=p.buildDocument({markdown},config);
  const pageMs=+(performance.now()-start).toFixed(6);
  const lines=doc.blocks.flatMap(b=>b.lines.map(l=>[l.text,px(l.bbox.x),px(l.bbox.y),px(l.bbox.width),
    px(l.bbox.height),px(l.baseline),l.segments?.filter(s=>s.mathRender).map(({width,mathRender:r})=>
      [px(width),px(r.widthPx),px(r.heightPx),px(r.ascentPx),px(r.depthPx)])??[]]));
  console.log(JSON.stringify({...c,markdown,config,lines,pageMs}));
}
console.error(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),node:process.version,
  missing:[...missing],cases:cases.length,peakKiB:process.resourceUsage().maxRSS}));
