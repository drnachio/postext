// Compare the cost of staging bytes with indexing and reading a retained
// archive. Load the independent JS value reader only after measurements.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,statSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const [file,frames,...flags]=process.argv.slice(2);
if(!frames)throw Error('Usage: compact-bindings.mjs SESSION-MODULE FRAME-DIRECTORY [--baseline] [--smoke]');
const baseline=flags.includes('--baseline'),iterations=flags.includes('--smoke')?2:101;
const backend=file.endsWith('.node')?'native':'wasm';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const sha=buf=>createHash('sha256').update(buf).digest('hex');
const control=k=>JSON.parse(readFileSync(new URL('./baseline/compact-'+k+'.json',import.meta.url))).fixtures;
const controls=[control('wasm'),control('native')];
const start=performance.now();
const {SessionLibrary,SessionError}=await import(pathToFileURL(require.resolve('postext/session')));
const api=backend==='native'?require(resolve(file)):(await WebAssembly.instantiate(readFileSync(file))).instance.exports;
const library=new SessionLibrary(api),session=library.session();
const initMs=performance.now()-start;
const result={backend,protocol:api.px_version(),runtime:process.version,binaryBytes:statSync(file).size,
  initMs,iterations,baseline,fixtures:{}};
const files=Object.keys(controls[0]);
const selected=new Map();
try{
  const features=session.capabilities();
  assert.equal(features.compactVdt,baseline?undefined:1);
  for(const name of files){
    const read=()=>readFileSync(join(frames,name+'.pvdt'));
    const bytes=read(),hash=sha(bytes),r=controls[0][name];
    for(const c of controls)assert.equal(hash,c[name].sha256);
    const samples={};
    const measure=(op,fn)=>{
      const times=samples[op]=[];
      let answer;
      for(let i=0;i<iterations;i++){
        const t=performance.now();
        answer=fn();
        times.push(+(performance.now()-t).toFixed(6));
      }
      return answer;
    };
    const stats=result.fixtures[name]={sha256:hash,bytes:bytes.length,pages:r.pages,blocks:r.blocks,samples};
    measure('control',()=>session.capabilities());
    // A real, deliberately invalid command stages the same bytes and
    // returns a small error. Do not subtract it from a successful call.
    const rejected=measure('rejectPayload',()=>{
      try{session.request(baseline?'openCompact':'capabilities',{},bytes)}
      catch(e){if(e instanceof SessionError&&e.code==='configuration')return true;throw e}
      return false;
    });
    assert.equal(rejected,true);
    if(!baseline){
      const info=measure('open',()=>session.openCompact(bytes));
      for(const field of ['version','pages','blocks','byteLength','stringCount','f64Count','deltaIntCount']){
        assert.equal(info[field],r[field],field);
      }
      assert.equal(info.checksum,true);
      const {archive}=info,pi=Math.floor(r.pages*3/4),bi=Math.floor(r.blocks*3/4);
      const page=measure('page',()=>session.compactPage(pi,archive));
      const block=measure('block',()=>session.compactBlock(bi,archive));
      assert.deepEqual(measure('info',()=>session.compactInfo(archive)),info);
      assert.equal(sha(measure('document',()=>session.compactDocument(archive))),hash);
      stats.page={bytes:page.length,sha256:sha(page)};
      stats.block={bytes:block.length,sha256:sha(block)};
      selected.set(name,{pi,bi,page,block});
      session.closeCompact(archive);
    }
    stats.rss=process.memoryUsage().rss;
    console.error(backend,name,hash.slice(0,12),stats.page?.bytes,stats.block?.bytes);
  }
  result.peakKiB=process.resourceUsage().maxRSS;
}finally{session.close()}
if(!baseline){
  const p=await import(pathToFileURL(require.resolve('postext')));
  assert.equal(p.activeEngineKind(),backend);
  for(const [name,{pi,bi,page,block}] of selected){
    const doc=p.decodeCompactVdt(readFileSync(join(frames,name+'.pvdt')));
    for(const [input,expected] of [[page,doc.pages[pi]],[block,doc.blocks[bi]]]){
      assert.deepEqual(p.decodeCompactValue(input),expected);
      assert.equal(sha(p.encodeCompactVdt(expected)),sha(input));
    }
  }
}
console.log(JSON.stringify(result));
