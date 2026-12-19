// Capture the installed public math conversion and speech output. The
// native reader is compared against these records without a JS dependency.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=name=>import(pathToFileURL(require.resolve(name)).href);
const p=await load('postext');
const b=await load('postext/braille');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const cases=readFileSync(0,'utf8').trim().split('\n').filter(Boolean).map(line=>JSON.parse(line));
const start=performance.now();
await p.initMathEngine();
const init=performance.now()-start;
for(const {tex,display=false,occurrences=1} of cases){
  const time=performance.now();
  const math=p.mathMLOf(tex,display);
  const mid=performance.now();
  const braille=await p.mathBraille(tex,display,'nemeth');
  const end=performance.now();
  console.log(JSON.stringify({tex,display,occurrences,math,braille,ascii:braille?b.brailleAscii(braille):null,
    mathMs:+(mid-time).toFixed(6),brailleMs:+(end-mid).toFixed(6)}));
}
console.error(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),node:process.version,
  initMs:init,cases:cases.length,peakKiB:process.resourceUsage().maxRSS}));
