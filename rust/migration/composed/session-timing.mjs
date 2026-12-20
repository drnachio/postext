// Time the public page call on a composed session. Keep opening, layout
// and reference projection outside the timed region. The caller chooses
// two saved builds and an exclusive output file.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {cases as placements} from './modular.mjs';
import {cases as folios} from './pagemarks.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,...options]=process.argv.slice(2);
if(!output)throw Error('session-timing.mjs module.wasm addon.node new-file.ndjson [--baseline]');
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const fonts=['400','400i'].map(suffix=>[readFileSync(new URL(
  '../../../packages/postext-cli/fonts/EBGaramond-'+suffix+'.ttf',import.meta.url)),
  {family:'EB Garamond',weight:400,italic:suffix.endsWith('i')}]);

const expected=readFileSync(new URL('../baseline/composed/session-frames.ndjson',import.meta.url),
  'utf8').trim().split('\n').map(line=>JSON.parse(line));
const modules=placements(),marks=folios();
const probes=[
  [modules,'named',0], [modules,'turn-grid',0], [modules,'nested',0],
  [marks,'left-numbered',1], [marks,'rewrap-165',1], [marks,'long',16],
];
const rows=[];
for(const [inputs,key,index] of probes){
  const {config,markdown}=inputs.find(c=>c.key===key);
  let reference;
  for(const [host,library] of Object.entries(libraries)){
    const session=library.session();
    try{
      for(const [bytes,face] of fonts)session.registerFont(bytes,face);
      session.open(markdown,{config,locale:'en'});
      const {pages}=session.compose();
      const group=inputs===modules?'modular':'pagemarks';
      const source=expected.find(row=>row.suite===group&&row.key===key);
      assert.equal(pages,source.pages.length,key);
      assert.ok(pages>index,key);
      const page=session.page(index);
      assert.ok(page.composed?.frames.length,key);
      const marked=page.composed.frames.filter(f=>f.marks?.length);
      if(!options.includes('--baseline')){
        if(inputs===marks)assert.ok(marked.length && marked.every(f=>f.markBoxes?.length),key);
        else assert.ok(page.composed.modules?.length,key);
      }
      if(reference)assert.deepEqual(page,reference,key);
      reference=page;
      const ms=[];
      for(let i=0;i<106;i++){
        const start=performance.now();
        const value=session.page(index);
        const delta=performance.now()-start;
        if(i>=5)ms.push(Math.round(delta*1e6)/1e6);
        assert.equal(value.index,index);
      }
      const bytes=Buffer.byteLength(JSON.stringify(page));
      const ordered=ms.toSorted((a,b)=>a-b);
      const summary=[50,95,99].map(k=>ordered[k].toFixed(4)).join('/');
      console.log(key,host,pages,bytes,summary);
      rows.push({key,host,index,pages,bytes,ms});
    }finally{session.close();}
  }
}
writeFileSync(output,rows.map(r=>JSON.stringify(r)+'\n').join(''),{flag:'wx'});
