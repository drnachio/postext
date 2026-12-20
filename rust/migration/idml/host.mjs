// Eight independent InDesign controls. Host resolution is measured
// separately from package/part parsing and conversion of a retained model.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {asset,backend,colours,encode,formats,geometry,hash,id,initMs,order,root,styles,timer} from './controls.mjs';

const [dest,...flags]=process.argv.slice(2);
if(!dest)throw Error('Usage: host.mjs NEW-DIRECTORY [--smoke]');
mkdirSync(dest);
const iterations=flags.includes('--smoke')?2:101;
const files=['reference','anchored','book-flow','cjk-rtl','links-notes','magazine-pages','styles','tables'];
const fixtures={};
const picture=name=>readFileSync(new URL('packages/postext-idml/corpus/pictures/'+name,root));
const photos=new Map(['sea.png','lamp.png'].map(name=>[name,new Uint8Array(picture(name))]));
const linked={linkBytes:link=>photos.get(link.name)};
const policies={auto:{},flow:{layout:'flow'},pages:{layout:'pages'},review:{
  ...linked,conditions:'all',hiddenLayers:'include',hiddenObjects:'include',
  pasteboard:'include',nonPrinting:'include',trackedChanges:'reject',masterItems:true,
}};
for(const name of files){
  const relative='packages/postext-idml/src/__fixtures__/'+(name==='reference'?'':'corpus/')+name+'.idml';
  const file=new Uint8Array(readFileSync(new URL(relative,root)));
  const samples={},measure=timer(samples,iterations);
  const pkg=measure('open',()=>id.openIdml(file));
  const parts=pkg.names.map(path=>({path,...asset(pkg.bytes(path))}));
  const model=measure('read',()=>id.readIdml(file));
  const original=encode(model);
  const values={parts,model};
  for(const [op,fn] of Object.entries({geometry,styles,formats,colours,order,inspect:id.inspectIdml})){
    values[op]=measure(op,()=>fn(model));
  }
  for(const [key,policy] of Object.entries(policies)){
    const run=()=>id.idmlToPostext(model,policy);
    values[key]=key==='auto'?measure('convert',run):run();
  }
  const whole=measure('import',()=>id.idmlToPostext(file));
  assert.equal(encode(whole),encode(values.auto),name+' in-memory conversion differs');
  assert.equal(encode(model),original,name+' resolver modified the model');
  const sections={};
  for(const [key,data] of Object.entries(values)){
    const text=encode(data);
    writeFileSync(join(dest,name+'.'+key+'.json'),text);
    sections[key]={bytes:Buffer.byteLength(text),sha256:hash(text)};
  }
  fixtures[name]={source:relative,...asset(file),parts:parts.length,
    rawBytes:parts.reduce((n,r)=>n+r.length,0),pages:values.inspect.pages,
    stories:model.stories.size,items:values.geometry.length,
    paragraphs:[...model.stories.values()].reduce((n,r)=>n+r.paragraphs.length,0),
    layout:whole.layout,verdict:whole.report.verdict,readerWarnings:model.warnings.length,
    findings:whole.report.findings.length,rss:process.memoryUsage().rss,sections,samples};
  console.error(backend,name,whole.layout,whole.report.verdict,whole.report.findings.length,hash(original).slice(0,12));
}
console.log(JSON.stringify({backend,runtime:process.version,iterations,initMs,fixtures,peakKiB:process.resourceUsage().maxRSS}));
