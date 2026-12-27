// Maintainer tool only. Write what Postext 1.x makes of a list of formulas,
// one JSON array a line, for crates/engine/tests/math_reference.
// Input is the same JSONL as math-host.mjs.
//   POSTEXT_ENGINE=native node migration/math-parity.mjs < formulas.jsonl
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),word=await load('postext/word');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await p.initMathEngine();
await word.initTexToOmml();
const round=n=>+n.toFixed(6);
/** FNV-1a of the UTF-8 text, in 64 bits. */
function hash(text){
  let h=0xcbf29ce484222325n;
  for(const b of Buffer.from(text))h=BigInt.asUintN(64,(h^BigInt(b))*0x100000001b3n);
  return h.toString(16);
}
/** Number of segments, then the sums of their horizontal and vertical places. */
function ink(paths){
  let n=0,x=0,y=0;
  for(const {d} of paths)for(const [,letter,rest] of d.matchAll(/([A-Z])([^A-Z]*)/g)){
    assert.ok('MLQCZ'.includes(letter),letter);
    n++;
    (rest.match(/-?[\d.]+(?:e-?\d+)?/g)??[]).forEach((v,i)=>i%2?y+=+v:x+=+v);
  }
  return [n,round(x),round(y)];
}
for(const line of readFileSync(0,'utf8').trim().split('\n')){
  const {tex,display=false}=JSON.parse(line);
  const m=p.mathMLOf(tex,display);
  if(m.error!==undefined||!m.mathml||m.mathml.includes('<merror')){
    console.log(JSON.stringify([tex,+display]));
    continue;
  }
  // The input processor marks its own notation of bars with an attribute
  // that is not of MathML.
  const mathml=m.mathml.replaceAll(' braketbar="true"','').match(/<semantics>(.*)<annotation /s)[1];
  p.clearMathCache();
  const r=p.renderMath(tex,display,16,{lineBoxPx:20,containerWidthPx:480});
  const omml=word.texToOmml(tex,display,{size:22});
  console.log(JSON.stringify([tex,+display,mathml,m.labels,m.unknownMacros,
    [r.widthPx,r.ascentPx,r.depthPx].map(round),ink(r.paths),omml&&hash(omml.replaceAll('&quot;','"'))]));
}
