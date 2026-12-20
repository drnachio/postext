// Read the public 1.x model and inspect its structure independently of
// the conversion. Never derive expected findings from the native reader.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const word = await load('postext/word');
assert.equal((await load('postext')).activeEngineKind(),process.env.POSTEXT_ENGINE);
const [dir,mode] = process.argv.slice(2);
const files = readdirSync(dir).filter(name=>name.endsWith('.docx')).sort();
assert.ok(files.length);
for(const file of files) {
  const id = file.slice(0,-5);
  const bytes = new Uint8Array(readFileSync(join(dir,file)));
  const doc = word.readDocx(bytes);
  const template = word.parseTemplate(doc.embeddedTemplate) ?? word.emptyTemplate();
  const config = {};
  const inspect = () => {
    const report = word.analyzeDocx(doc,template,config);
    const tracking = word.applyStyleTracking(config,word.wordStyleTracking(doc,template,config));
    return {report,tracking};
  };
  const expected = inspect();
  if (mode!=='--bench') {
    console.log(JSON.stringify({id,...expected}));
    continue;
  }
  for(let i=0;i<5;i++) inspect();
  const ms=[];
  for(let i=0;i<101;i++) {
    const start=performance.now();
    const result=inspect();
    ms.push(performance.now()-start);
    assert.deepEqual(result,expected);
  }
  ms.sort((a,b)=>a-b);
  console.log(JSON.stringify({id,n:ms.length,unit:'ms',p50:ms[50],p95:ms[95],p99:ms[99]}));
}
