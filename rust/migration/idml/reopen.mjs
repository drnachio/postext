// Read the frozen writer jobs using the public 1.x API. No document is
// authored by this driver. This corpus is independent of the Adobe inputs.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {asset,backend,encode,hash,id,initMs,timer} from './controls.mjs';

const [packages,dest,...flags]=process.argv.slice(2);
if(!dest)throw Error('Usage: reopen.mjs IDML-DIRECTORY NEW-DIRECTORY [--smoke|--long]');
mkdirSync(dest);
const controls=['native','wasm','native-repeat'].map(k=>JSON.parse(readFileSync(new URL('../baseline/idml/write-'+k+'.json',import.meta.url))).fixtures);
const iterations=flags.includes('--smoke')?1:flags.includes('--long')?101:11;
const fixtures={};
for(const name of Object.keys(controls[0])){
  const bytes=new Uint8Array(readFileSync(join(packages,name+'.idml')));
  for(const control of controls)assert.equal(hash(bytes),control[name].sha256);
  const samples={};
  const doc=timer(samples,iterations)('read',()=>id.readIdml(bytes));
  const model=encode(doc);
  const modelBytes=Buffer.from(model);
  writeFileSync(join(dest,name+'.model.json'),modelBytes);
  const pages=doc.spreads.reduce((n,s)=>n+s.pages.length,0);
  assert.equal(pages,controls[0][name].pages);
  assert.equal(doc.stories.size,controls[0][name].stories);
  assert.deepEqual(doc.warnings,controls[0][name].readerWarnings);
  fixtures[name]={...asset(bytes),model:asset(modelBytes),samples,pages,stories:doc.stories.size,rss:process.memoryUsage().rss};
  console.error(backend,name,pages,modelBytes.length,hash(modelBytes).slice(0,12));
}
console.log(JSON.stringify({backend,runtime:process.version,iterations,initMs,fixtures,peakKiB:process.resourceUsage().maxRSS}));
