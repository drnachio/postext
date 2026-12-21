// Time the complete retained edit call in a book with a finding on
// every page. Inspect all diagnostics only outside the timed section.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {loadavg} from 'node:os';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,...options]=process.argv.slice(2);
if(!output)throw Error('session-divisions.mjs module.wasm addon.node new-file.ndjson [--baseline] [--smoke]');
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const fonts=[400,700].map(weight=>[readFileSync(new URL(
  '../../../packages/postext-cli/fonts/EBGaramond-'+weight+'.ttf',import.meta.url)),{family:'EB Garamond',weight}]);
const control=JSON.parse(readFileSync(new URL('./word-cost.json',import.meta.url)));
const baseline=options.includes('--baseline'),smoke=options.includes('--smoke');
const outputRows=[];
const bytes=value=>Buffer.byteLength(JSON.stringify(value));
function measure(host,library,count){
  const first='PDF/UA',second='CLIMATE',n=count/2;
  const pages=Array(count).fill(control.markdown.replace(first,'PDF/X'));
  pages[n]=control.markdown;
  const source=pages.join('\n\n:::pagebreak\n\n'),start=source.indexOf(first);
  assert.ok(start>0);
  const session=library.session();
  const times={edit:[]},size={},load=[loadavg()[0]];
  if(!baseline)times.diagnostic=[];
  try{
    for(const [data,face] of fonts)session.registerFont(data,face);
    const features=session.capabilities();
    if(!baseline)assert.equal(features.wordDivisions,true);
    session.open(source,{config:control.config,locale:'en'});
    const original=session.compose();
    assert.equal(original.pages,count);
    assert.equal(original.diagnostics,count);
    const samples=smoke?2:101;
    for(let i=0;i<5+samples;i++){
      const changed=i%2===0;
      const [old,text]=changed?[first,second]:[second,first];
      const change={chapter:0,start,end:start+old.length,text};
      const began=performance.now();
      const update=session.edit(change);
      const ms=performance.now()-began;
      const total=count+Number(changed);
      assert.equal(update.diagnostics,total);
      assert.equal(update.reflow,'paragraph');
      assert.equal(update.statistics.reusedPages,count-1);
      assert.deepEqual(update.damage.map(d=>d.page),[n]);
      if(i>=5)times.edit.push(ms);
      let last;
      if(!baseline){
        const then=performance.now();
        last=session.diagnostic(total-1);
        const elapsed=performance.now()-then;
        if(i>=5)times.diagnostic.push(elapsed);
        assert.equal(last.page,count-1);
        assert.deepEqual(last.line,{page:count-1,fragment:0,line:1});
        assert.equal(last.source.start.utf8,source.lastIndexOf('PDF/X')+Number(changed));
      }
      if(i===5||i===6||i===samples+4){
        const all=session.diagnostics();
        assert.equal(all.length,total);
        assert.equal(all[n].code,changed?'wordDividedBySyllable':'wordDividedByCharacter');
        assert.equal(all[n].source.start.utf16,start);
        assert.equal(all.at(-1).source.start.utf16,source.lastIndexOf('PDF/X')+Number(changed));
        size.edit=bytes(update);
        size.all=bytes(all);
        if(!baseline){
          const {line,...rest}=last;
          assert.equal(line.page,count-1);
          assert.deepEqual(rest,all.at(-1));
          assert.equal(session.diagnostic(total),null);
          size.diagnostic=bytes(last);
        }
      }
    }
  }finally{session.close();}
  load.push(loadavg()[0]);
  return {host,count,load,times,size};
}
for(const count of smoke?[10]:[100,500,1000,5000]){
  for(const [host,library] of Object.entries(libraries)){
    const row=measure(host,library,count);
    outputRows.push(row);
    for(const [op,samples] of Object.entries(row.times)){
      const sorted=samples.slice().sort((a,b)=>a-b);
      console.log(count,host,op,(smoke?[1]:[50,95,99]).map(i=>sorted[i].toFixed(5)).join('/'),
        row.size[op],row.size.all);
    }
  }
}
writeFileSync(output,outputRows.map(row=>JSON.stringify(row)+'\n').join(''),{flag:'wx'});
