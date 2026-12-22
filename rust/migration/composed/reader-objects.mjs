// Compare complete reflowable publications using cold and retained sources.
// Invoke from the repository root with the two current session binaries.
import {strict as assert} from 'node:assert';
import {readFileSync,mkdirSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';

const [wasmPath,addonPath,output,mode]=process.argv.slice(2);
if(!output)throw Error('reader-objects.mjs module.wasm addon.node new-folder [--before|--fixed]');
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const {title,identifier,date,language,config,markdown}=JSON.parse(readFileSync('rust/migration/inline-reader.json'));
const metadata={title,identifier,language,modified:date};
const fonts=[
  ['apps/web/public/fonts/Lora-Regular.ttf',['Lora','EB Garamond','Open Sans','serif','monospace']],
  ['packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf',['IBM Plex Sans Arabic']]
].map(([file,names])=>[readFileSync(file),names]);
function open(lib){
  const s=lib.session();
  for(const [bytes,names] of fonts)for(const family of names)
    for(const weight of [400,600,700])for(const italic of [false,true])s.registerFont(bytes,{family,weight,italic});
  return s;
}
function measure(data,name,run,check,setup){
  const times=[];
  for(let i=-5;i<101;++i){
    const session=setup?.();
    const t=performance.now(),item=run(session),dt=performance.now()-t;
    if(i>=0)times.push(dt);
    session?.close();
    if(check)check(item);
  }
  times.sort((a,b)=>a-b);
  data.push({name,p50:times[50],p95:times[95],p99:times[99]});
}
mkdirSync(output);
const packet={node:process.version,n:101,warmup:5,unit:'ms',hosts:{}};
const reference=new Map();
const fixed=mode==='--fixed';
// Standalone SVG uses the document title even if publication metadata
// supplies the same title for the chapter assets.
const documentName=fixed?title:'x.md';
for(const [host,library] of [['wasm',await SessionLibrary.fromWasm(wasm)],['node',new SessionLibrary(require(resolve(addonPath)))]]){
  const s=open(library),data=[];
  packet.hosts[host]=data;
  const consume=session=>session.open(markdown,{name:documentName,locale:language,config});
  measure(data,'open-and-compose',session=>{consume(session);return session.compose()},null,()=>open(library));
  consume(s);s.compose();
  const exportAs=(session,format)=>Buffer.from(session.export(format,{metadata,embedFonts:format==='pdf'}));
  let text=markdown;
  for(const [key,a,b] of [['source'],['price','52,5','107,50'],['colour','#18ac','#a74120'],
    ['value','[ ]','[ready]'],['rtl','بغداد','الجزائر']]){
    if(a){
      const start=text.indexOf(a);
      assert.ok(start>=0);
      s.edit({chapter:0,start,end:start+a.length,text:b});
      text=text.replace(a,b);
    }
    const other=open(library);
    other.open(text,{name:documentName,locale:language,config});
    other.compose();
    const files=[['html-flow','html'],['epub','epub']];
    if(fixed){
      files.push(['html','fixed.html'],['epub-fixed','fixed.epub'],['svg','svg']);
      // An edited revision has a distinct XMP instance identifier.
      // Compare only like revisions, as in session-previews.mjs.
      if(key==='source')files.push(['pdf','pdf']);
    }
    for(const [format,ext] of files){
      const got=exportAs(s,format),name=key+'.'+ext;
      assert.ok(got.equals(exportAs(other,format)),host+' retained '+name);
      if(!reference.has(name)){
        reference.set(name,got);
        writeFileSync(output+'/'+name,got);
      }
      assert.ok(got.equals(reference.get(name)),host+' '+name);
      if(key==='source'){
        measure(data,format,()=>exportAs(s,format),sample=>assert.ok(sample.equals(got)));
        data.at(-1).bytes=got.length;
      }
      if(fixed&&(ext==='svg'||ext==='fixed.html'))assert.doesNotMatch(got.toString(),/[\u2064\ue1a0]/);
      if(ext==='html'&&mode!=='--before'){
        const html=got.toString();
        assert.doesNotMatch(html,/[\u2064\ue1a0]/);
        assert.equal(html.split('class="pt-swatch"').length-1,12);
        assert.equal(html.split('class="pt-chip ').length-1,24);
        for(const [old,fresh] of [['52,5','107,50'],['#1188aacc','#a74120'],['بغداد','الجزائر']]){
          assert.ok(html.includes(text.includes(fresh)?fresh:old));
          assert.ok(!html.includes(text.includes(fresh)?old:fresh));
        }
      }
    }
    other.close();
  }
  s.close();
}
console.log(JSON.stringify(packet,null,2));
