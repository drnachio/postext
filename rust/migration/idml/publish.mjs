// Feed the 1.x writer pre-composed, frozen pages. The VDT decoder,
// independent read-back and byte checks are outside the writer timer.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {asset,backend,encode,hash,id,initMs,p,timer} from './controls.mjs';

const [frames,dest,...flags]=process.argv.slice(2);
if(!dest)throw Error('Usage: publish.mjs FRAMES NEW-DIRECTORY [--smoke]');
mkdirSync(dest);
const iterations=flags.includes('--smoke')?1:101;
const controls=['native','wasm'].map(k=>JSON.parse(readFileSync(new URL('../baseline/compact-'+k+'.json',import.meta.url))).fixtures);
const fixtures={};
const run=(name,doc,policy,source)=>{
  const samples={},measure=timer(samples,iterations);
  const options={docs:[doc],title:'Postext IDML test',...policy};
  const output=measure('publish',()=>id.idmlDocument(options));
  const warnings=[];
  const again=id.idmlDocument({...options,onWarning:w=>warnings.push(w)});
  assert.equal(hash(output.bytes),hash(again.bytes),name+' nondeterministic package');
  const data=output.bytes;
  const pkg=id.openIdml(data);
  const model=id.readIdml(data);
  const pages=model.spreads.reduce((n,s)=>n+s.pages.length,0);
  assert.equal(pages,doc.pages.length);
  const links=output.links.map(({path,bytes})=>({path,...asset(bytes)}));
  const fonts=output.fonts.map(({path,bytes})=>({path,...asset(bytes)}));
  const parts=pkg.names.map(path=>({path,...asset(pkg.bytes(path))}));
  const manifest=encode({parts,links,fonts,warnings,readerWarnings:model.warnings});
  writeFileSync(join(dest,name+'.idml'),data);
  writeFileSync(join(dest,name+'.parts.json'),manifest);
  fixtures[name]={source,policy,...asset(data),parts:pkg.names.length,manifest:hash(manifest),links,fonts,
    warnings,readerWarnings:model.warnings,pages,stories:model.stories.size,
    paragraphs:[...model.stories.values()].reduce((n,s)=>n+s.paragraphs.length,0),rss:process.memoryUsage().rss,samples};
  console.error(backend,name,pages,model.stories.size,data.length,hash(data).slice(0,12),samples.publish[0]);
};
for(const name of Object.keys(controls[0])){
  const bytes=readFileSync(join(frames,name+'.pvdt')),digest=hash(bytes);
  for(const c of controls)assert.equal(c[name].sha256,digest);
  const doc=p.decodeCompactVdt(bytes);
  run(name,doc,{},digest);
  if(!name.startsWith('pages-')){
    run(name+'-frames',doc,{text:'frames',spreads:'facing'},digest);
    run(name+'-reflow',doc,{lineBreaks:'reflow',text:'thread'},digest);
  }
}
console.log(JSON.stringify({backend,runtime:process.version,iterations,initMs,fixtures,peakKiB:process.resourceUsage().maxRSS}));
