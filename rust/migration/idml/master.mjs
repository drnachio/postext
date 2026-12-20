// Additional focused control. The original 12 host projections remain
// immutable, including their original model and import-policy coverage.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {asset,backend,encode,hash,id,initMs,root,timer} from './controls.mjs';

const [dest]=process.argv.slice(2);
if(!dest)throw Error('Usage: master.mjs NEW-DIRECTORY');
mkdirSync(dest);
const controls=['native','wasm'].map(k=>JSON.parse(readFileSync(new URL('../baseline/idml/read-'+k+'.json',import.meta.url))).fixtures);
const iterations=101;
const fixtures={};
for(const [name,row] of Object.entries(controls[0])){
  const bytes=new Uint8Array(readFileSync(new URL(row.source,root)));
  for(const control of controls)assert.equal(hash(bytes),control[name].sha256);
  const doc=id.readIdml(bytes);
  const pages=doc.spreads.flatMap(s=>s.pages);
  const samples={};
  const result=timer(samples,iterations)('master',()=>pages.map(page=>({
    page:page.self,items:id.masterItems(doc,page).map(({item,master,masterPage,...rest})=>({
      item:item.self,master:master.self,masterPage:masterPage.self,...rest,
    })),
  })));
  const projection=Buffer.from(encode(result));
  writeFileSync(join(dest,name+'.master.json'),projection);
  const items=result.reduce((n,r)=>n+r.items.length,0);
  fixtures[name]={source:row.source,...asset(bytes),master:asset(projection),samples,items,pages:pages.length};
  console.error(backend,name,pages.length,items,hash(projection).slice(0,12));
}
console.log(JSON.stringify({backend,runtime:process.version,iterations,initMs,fixtures,peakKiB:process.resourceUsage().maxRSS}));
