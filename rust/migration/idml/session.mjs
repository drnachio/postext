// Measure a fresh live editing session from the same unmodified IDML.
// Keep inputs, integrity checks, export of the retained project and disk
// I/O outside the timed interval. The legacy path includes its transfer ZIP.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,statSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-idml/package.json',root));
const {unzipSync}=require('fflate');
const [file,delivery,projects,...flags]=process.argv.slice(2);
const direct=flags.includes("--direct");
const iterations=flags.includes('--smoke')?2:101;
const backend=file.endsWith('.node')?'native':'wasm';
const baseline=kind=>JSON.parse(readFileSync(new URL('../baseline/idml/'+kind+'-'+backend+'.json',import.meta.url)));
const read=path=>new Uint8Array(readFileSync(path));
const hash=data=>createHash('sha256').update(data).digest('hex');
const early=performance.now();
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const api=backend==='native'?require(resolve(file)):(await WebAssembly.instantiate(read(file))).instance.exports;
const library=new SessionLibrary(api);
const moduleMs=performance.now()-early;
let id,createBundle,encode;
if(!direct){
  const legacy=await import('./controls.mjs');
  assert.equal(backend,legacy.backend);
  ({id,encode}=legacy);
  ({createBundle}=await import(pathToFileURL(require.resolve('postext/bundle'))));
}
const legacy=direct?baseline('session').fixtures:null;
const decode=b=>JSON.parse(new TextDecoder().decode(b));
const reader=baseline('read').fixtures;
const controls=baseline('books').fixtures;
const inventory=baseline('archive');
const archive=read(join(delivery,backend,'shop.zip'));
assert.equal(hash(archive),inventory.input.sha256);
const inputs=Object.entries(reader).map(([name,value])=>{
  const data=read(new URL(value.source,root));
  assert.equal(hash(data),value.sha256);
  return [name+'.auto',data];
});
for(const [i,name] of ['Shop/Book.IDML','Shop/older/Copy.idml'].entries())inputs.push(['doc'+i,archive,name]);
const fixtures={};
const rounded=t=>+t.toFixed(6);
for(const [name,data,member] of inputs){
  const bytes=read(join(projects,backend,name+'.json'));
  assert.equal(hash(bytes),controls[name].output);
  const reference=decode(bytes);
  let expected;
  if(direct){
    const path=join(member?delivery:flags[flags.indexOf('--direct')+1],backend,name+'.json');
    const captured=read(path);
    assert.equal(hash(captured),controls[name].import);
    const {layout,reason,report,fonts,missingLinks}=decode(captured);
    expected={layout,reason,report,fonts,missingLinks};
    assert.equal(hash(JSON.stringify(expected)),legacy[name].review);
    assert.equal(hash(data),legacy[name].source);
  }
  const times=[];
  let info,transferred,review;
  for(let i=0;i<iterations;i++){
    const session=library.session();
    try{
      let current,warnings=[];
      if(direct){
        const settings=member?{document:member}:{};
        const start=performance.now();
        const opened=session.openIdml(data,settings);
        times.push(rounded(performance.now()-start));
        const {idml,...summary}=opened;
        current=summary;
        assert.deepEqual(current,legacy[name].info);
        const {package:pkg,...converted}=idml;
        assert.deepEqual(converted,expected);
        if(member)assert.equal(pkg.document,member);else assert.equal(pkg,undefined);
        review=converted;
        transferred=data.length;
      }else{
        const start=performance.now();
        const zip=member?id.openIdmlArchive(data):null;
        const result=id.idmlToPostext(zip?zip.document(member):data,zip?{
          linkBytes:link=>zip.linkBytes(link,member),fontFiles:zip.fontFiles(),
        }:{});
        const packed=await createBundle({...id.importBundleInput(result),mtime:new Date(1980,0,1)});
        current=session.open(packed.bytes,{kind:'bundle'});
        times.push(rounded(performance.now()-start));
        if(!i||i===iterations-1){
          assert.equal(hash(encode(result)),controls[name].import);
          const {layout,reason,report,fonts,missingLinks}=result;
          review=JSON.parse(JSON.stringify({layout,reason,report,fonts,missingLinks}));
          transferred=packed.bytes.length;
          warnings=packed.warnings;
        }
      }
      if(!i||i===iterations-1){
        const files=unzipSync(session.bundle());
        const manifest=JSON.parse(new TextDecoder().decode(files['preset.json']));
        delete files['preset.json'];
        const hashes=Object.fromEntries(Object.entries(files).map(([k,b])=>[k,{length:b.length,sha256:hash(b)}]));
        assert.deepEqual({manifest,files:hashes,warnings},reference);
      }
      info??=current;
      assert.deepEqual(current,info);
    }finally{session.close()}
  }
  fixtures[name]={source:hash(data),info,review:hash(JSON.stringify(review)),transferred,times,
    rss:process.memoryUsage().rss};
  console.error(backend,name);
}
console.log(JSON.stringify({backend,direct,iterations,moduleMs,programBytes:statSync(file).size,
  runtime:process.version,fixtures,peakKiB:process.resourceUsage().maxRSS}));
