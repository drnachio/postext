// Run from the repository root. Read only the preceding packet and use
// exclusive creation for the new measurements. No network or host fonts.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {previewInputs} from './preview-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,control]=process.argv.slice(2);
if(!control)throw Error('preview-timing.mjs module.wasm addon.node new-file.json --before|before.json');
const before=control==='--before'?null:JSON.parse(readFileSync(control));
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const packet={node:process.version,platform:process.platform,arch:process.arch,
  wasm:readFileSync(wasmPath).length,addon:readFileSync(addonPath).length,
  unit:'ms',percentiles:[50,95,99],warmups:10,samples:301,rows:[]};
function percentiles(ms){
  ms.sort((a,b)=>a-b);
  return packet.percentiles.map(p=>Number(ms[Math.ceil(ms.length*p/100)-1].toFixed(6)));
}
const bytes=r=>Buffer.byteLength(JSON.stringify(r));
const sha=r=>createHash('sha256').update(JSON.stringify(r)).digest('hex');
for(const row of previewInputs(readFileSync)){
  const {key,fonts,markdown,config,locale,edit}=row;
  const earlier=before?.rows.find(r=>r.key===key);
  const original=markdown.slice(edit.start,edit.end);
  const undo={...edit,text:original,end:edit.start+edit.text.length};
  const item={key};
  const reference=new Map();
  for(const [host,library] of Object.entries(libraries)){
    const s=library.session();
    try{
      const detail=!!s.capabilities().previewGlyphs;
      assert.equal(detail,!!before,key+' capability');
      for(const [family,file] of fonts)s.registerFont(readFileSync(file),{family});
      s.open(markdown,{config,locale});
      s.compose();
      const p=s.preview(edit);
      const added=key==='chip'&&!!s.capabilities().runLinks;
      assert.equal(p===null,key==='chip'&&!added,key+' preview availability');
      const hash=sha(p);
      if(earlier){
        if(added){
          assert.equal(earlier.previewSha256,sha(null),key+' previous fallback');
          assert.equal(p.preservesFlow,true,key);
        }else if(key==='code-wrap'&&process.argv.includes('--code-breaks')){
          // #2579. Both 1.149.1 hosts place seven boxes over two columns.
          // Keep the 217.81885 px overflow from #2575 independently pinned.
          assert.equal(earlier.previewSha256,'399a4e4c0228f4e51a9bd9e37346654aa3bdccc1954d2623633f9f9203990129',key);
          assert.deepEqual(p.lines.map(l=>l.text),['Write','echo','cacao','and','watch','all','the','news','here.']);
          assert.equal(hash,'f5dbe847f12a1dd2b34cdd7108c0c1aa0506c4ad528015a3fc45a0160fb8ba48',key);
        }else assert.equal(hash,earlier.previewSha256,key+' compatibility');
      }
      if(item.previewSha256)assert.equal(hash,item.previewSha256,key+' hosts');
      item.previewSha256=hash;
      const stats={};
      const queries={preview:()=>s.preview(edit)};
      if(detail)queries.positioned=()=>s.preview(edit,true);
      // Time only the forward edit and read. Reversals and validation
      // run outside the samples. Populate projection sizes at revision 1.
      for(const [op,query] of Object.entries(queries)){
        const reply=query();
        if(op==='positioned'&&p)assert.ok(reply.lines[0].glyphs,key);
        if(reference.has(op))assert.deepEqual(reply,reference.get(op),key);
        reference.set(op,reply);
        if(!item.bytes)item.bytes={};
        item.bytes[op]=bytes(reply);
        const ms=[];
        for(let i=-packet.warmups;i<packet.samples;i++){
          const start=performance.now(),got=query(),elapsed=performance.now()-start;
          if(i>=0)ms.push(elapsed);
          if(i===0||i===packet.samples-1)assert.deepEqual(got,reply,key);
        }
        stats[op]=percentiles(ms);
      }
      const commits=[],reads=[];
      for(let i=-packet.warmups;i<packet.samples;i++){
        const start=performance.now(),u=s.edit(edit),end=performance.now();
        const line=s.line(0,0,0,true),duration=performance.now()-end;
        if(i===-packet.warmups){
          if(reference.has('line'))assert.deepEqual(reference.get('line'),line,key);
          reference.set('line',line);
          item.bytes.firstLine=bytes(line);
          item.reflow=u.reflow;
        }
        assert.equal(u.reflow,item.reflow,key);
        if(i>=0){commits.push(end-start);reads.push(duration);}
        s.edit(undo);
      }
      assert.equal(Buffer.from(s.source(0)).toString(),markdown);
      stats.commit=percentiles(commits);
      stats.firstLine=percentiles(reads);
      item[host]=stats;
    }finally{s.close();}
  }
  packet.rows.push(item);
}
if(before)assert.deepEqual(packet.rows.map(r=>r.key),before.rows.map(r=>r.key));
writeFileSync(output,JSON.stringify(packet,null,2)+'\n',{flag:'wx'});
console.log(packet.rows.map(r=>r.key+' '+r.bytes.preview+' / '+(r.bytes.positioned??'-')+' / '+r.bytes.firstLine).join('\n'));
