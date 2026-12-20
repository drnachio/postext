// Run once per (module, size) so RSS and module instantiation start cold.
// host.mjs, engine/examples/native_bench.rs and this probe share a workload.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,statSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const [file,n,...flags]=process.argv.slice(2);
const math=flags.includes('--math');
const pages=Number(n);
const backend=file.endsWith('.node')?'node':'wasm';
const baseline=suffix=>JSON.parse(readFileSync(new URL(`./${math?'baseline-math':'baseline'}/host-${pages}-${suffix}.json`,import.meta.url),'utf8'));
const host=baseline('wasm'),original=baseline('native');
const iterations=host.iterations;
const font=name=>readFileSync(new URL('../../packages/postext-cli/fonts/'+name,import.meta.url));
const roman=font('EBGaramond-400.ttf'),sans=font('OpenSans-600.ttf');
const fontSHA256=createHash('sha256').update(roman).digest('hex');
const config={layout:{layoutType:'single'},bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false}}};
const input=Array.from({length:pages},(_,i)=>
  `Page ${i+1}. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here.`
).join('\n\n:::pagebreak\n\n');
const source=math?input.replaceAll('One word changes here.','The rule $x^2 + 1$ is used here.'):input;
const sourceBytes=Buffer.byteLength(source);
const page=Math.floor(pages*.75);
const start=source.indexOf(math?'1$':'One word',source.indexOf(`Page ${page+1}. `));
assert(start>=0);
for(const expected of [host,original]){
  assert.equal(fontSHA256,expected.fontSHA256);
  assert.equal(sourceBytes,expected.sourceBytes);
}
const samples={};
const now=()=>performance.now();
function time(key,fn){
  const before=now(),out=fn();
  (samples[key]??=[]).push(+(now()-before).toFixed(6));
  return out;
}
const init=now();
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const api=backend==='node'?require(resolve(file)):(await WebAssembly.instantiate(readFileSync(file))).instance.exports;
const library=new SessionLibrary(api);
const session=library.session();
try{
  session.registerFont(roman,{family:'EB Garamond'});
  session.registerFont(sans,{family:'Open Sans',weight:600});
  samples.init=[+(now()-init).toFixed(6)];
  time('open',()=>session.open(source,{config}));
  const full=time('full',()=>session.compose());
  assert.equal(full.pages,pages);
  const residentAfterLayout=process.memoryUsage().rss;
  const digest=()=>{
    const h=createHash('sha256');
    const px=x=>Math.round(x*100);
    let equations=0;
    for(let i=0;i<pages;++i){
      for(const f of session.page(i,math).fragments){
        for(const l of f.lines){
          h.update(JSON.stringify([i,f.column,l.text,l.source.start.utf16,l.source.end.utf16,
            ...l.bounds.map(px),px(l.baseline),l.hyphenated])+'\n');
          if(math)for(const run of l.runs){
            const r=run.equation;
            if(!r)continue;
            ++equations;
            h.update(JSON.stringify(['equation',r.tex,px(run.advance),px(r.width),px(r.height),
              px(r.ascent),px(r.depth)])+'\n');
          }
        }
      }
    }
    if(math)assert.equal(equations,pages);
    return h.digest('hex');
  };
  const fingerprint=time('verifyAllPages',digest);
  for(const expected of [host,original])assert.equal(fingerprint,expected.fingerprint);
  const [before,after]=math?['1','2']:['One','Two'];
  const change={chapter:0,start,end:start+before.length};
  for(let i=0;i<iterations;++i){
    const text=i%2?before:after,other=i%2?after:before;
    const u=time('edit',()=>session.edit({...change,text}));
    assert.equal(u.reflow,'paragraph');
    assert.equal(u.statistics.measured,1);
    assert.equal(u.statistics.parsedBlocks,1);
    assert.equal(u.statistics.reusedPages,pages-1);
    assert.equal(u.damage.length,1);
    assert.equal(u.damage[0].page,page);
    assert.equal(time('preview',()=>session.preview({...change,text:other})).preservesFlow,true);
    assert.equal(time('nearest',()=>session.nearest(page,265,300)).page,page);
    assert.equal(time('block',()=>session.block(0,3*page+1)).locations[0][0],page);
    assert.equal(time('summary',()=>session.summary()).revision,u.revision);
    assert.equal(time('version',()=>api.px_version()),1);
  }
  const residentAfterEdits=process.memoryUsage().rss;
  const editedHash=time('verifyAllPages',digest);
  for(const expected of [host,original])assert.equal(editedHash,expected.editedHash);
  const htmlBytes=time('html',()=>session.export('html')).length;
  const peakIncludingVerificationKiB=process.resourceUsage().maxRSS;
  console.log(JSON.stringify({protocol:api.px_version(),backend,runtime:process.version,binaryBytes:statSync(file).size,
    ...(math?{scenario:'math'}:{}),pages,iterations,sourceBytes,fontSHA256,fingerprint,editedHash,htmlBytes,residentAfterLayout,residentAfterEdits,
    peakIncludingVerificationKiB,samples}));
}finally{session.close();}
