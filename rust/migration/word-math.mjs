// Isolate Office Math conversion from Markdown and the package writer.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),word=await load('postext/word');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await word.initTexToOmml();
for(const row of readFileSync(0,'utf8').trim().split('\n').filter(Boolean)){
  const {tex,display=false,size=22}=JSON.parse(row);
  const t=performance.now();
  const omml=word.texToOmml(tex,display,{size});
  console.log(JSON.stringify({tex,display,size,omml,ms:+(performance.now()-t).toFixed(6)}));
}
