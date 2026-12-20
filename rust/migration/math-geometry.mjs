// Compare the installed renderer's occupied box and paint coordinates.
// Input is the same JSONL as math-host.mjs. Never use as an engine input.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const cases=readFileSync(0,'utf8').trim().split('\n').filter(Boolean).map(line=>JSON.parse(line));
const start=performance.now();
await p.initMathEngine();
const init=performance.now()-start;
for(const c of cases) {
  const {tex,display=false,em=16,lineBoxPx=20,containerWidthPx=480}=c;
  const options={lineBoxPx,containerWidthPx};
  p.clearMathCache();
  const t=performance.now();
  const result=p.renderMath(tex,display,em,options);
  const mid=performance.now();
  const again=p.renderMath(tex,display,em,options);
  const end=performance.now();
  assert.equal(again.widthPx,result.widthPx);
  const {widthPx,heightPx,ascentPx,depthPx,viewBox,paths,scale,error,svg}=result;
  console.log(JSON.stringify({...c,widthPx,heightPx,ascentPx,depthPx,viewBox,scale,error,paths,
    svg:process.argv.includes('--svg')?svg:undefined,
    coldMs:+(mid-t).toFixed(6),hotMs:+(end-mid).toFixed(6)}));
}
console.error(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),node:process.version,
  initMs:init,cases:cases.length,peakKiB:process.resourceUsage().maxRSS}));
