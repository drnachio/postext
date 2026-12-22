// Time one IDML export from a retained composition. Read the resulting
// archive separately to check the frame and the complete imported book.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {backend,hash,id,p,require,root} from './controls.mjs';
import {families,inlineFace} from '../composed/inline-inputs.mjs';

const [requests,binding,dest,...flags]=process.argv.slice(2);
if(!dest)throw Error('Usage: posters.mjs INPUTS original|SESSION FRESH-DIRECTORY [--smoke]');
const bytes=readFileSync(inlineFace);
const lamp=readFileSync(new URL('packages/postext-idml/corpus/pictures/lamp.png',root));
const reel=readFileSync(new URL('cookbook/pendulum-lab-video-players/assets/pendulum-small.mp4',root));
const get=name=>import(pathToFileURL(require.resolve(name)));
const {SessionLibrary}=await get('postext/session');
const bundle=await get('postext/bundle');
const lib=binding==='original'?null:backend==='native'?new SessionLibrary(require(resolve(binding))):
  await SessionLibrary.fromWasm(readFileSync(binding));
const host=(lib?'rust-':'')+backend;
if(!lib){
  const shaping=await get('postext/shaping');
  await shaping.measureWithFontFiles({onUnmeasuredFont:f=>assert.fail(f)});
  for(const name of families)for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(name,weight,style,bytes);
}
const rows=readFileSync(requests,'utf8').trim().split('\n').map(s=>JSON.parse(s));
assert.equal(rows.length,28);
mkdirSync(dest);
const results=[];
for(const {key,config,compact,resource,markdown} of rows){
  assert.match(key,/^[a-z0-9-]+$/);
  let send;
  const session=lib?.session();
  const warnings=[];
  try{
    if(session){
      for(const family of families)session.registerFont(bytes,{family});
      const preset={name:'Puerto',id:'puerto',version:1,configVersion:29,
        locale:'es',markdown:'one.md',config,resources:[resource]};
      session.openProject([['preset.json',Buffer.from(JSON.stringify(preset))],['one.md',Buffer.from(markdown)],
        ['lamp.png',lamp],['reel.mp4',reel]],{bundleMedia:compact});
      session.compose();
      // Match the direct Rust options. Neither registered face grants editable packaging.
      send=()=>session.export('idml',{embedFonts:true});
    }else{
      const resources=[compact?bundle.resourceFromSpec(resource):resource];
      const doc=p.buildDocument({markdown,resources},config);
      const opts={docs:[doc],title:'Puerto',resources,images:'embed',resourceBytes:file=>{
        assert.equal(file,'lamp.png');
        return lamp;
      }};
      send=()=>id.idmlDocument(opts).bytes;
      id.idmlDocument({...opts,onWarning:w=>warnings.push(w.code)});
    }
    const archive=Buffer.from(send());
    const ms=[];
    for(let i=-5;i<(flags.includes('--smoke')?2:101);++i){
      const start=performance.now(),next=send(),elapsed=performance.now()-start;
      if(i>=0)ms.push(+elapsed.toFixed(6));
      assert.ok(archive.equals(next),key+' changed bytes');
    }
    if(session)warnings.push(...session.exportDiagnostics().map(w=>w.code));
    const model=id.readIdml(archive);
    const frames=[...id.itemIndex(model).values()].map(q=>q.item).filter(q=>q.contentType==='GraphicType');
    assert.deepEqual(frames.map(f=>f.altText),['Velero'],key);
    const book=id.idmlToPostext(model,{layout:'pages'});
    assert.deepEqual(book.resources.map(r=>[r.kind,r.altText]),[['bitmap','Velero']],key);
    writeFileSync(join(dest,key+'.idml'),archive,{flag:'wx'});
    results.push({key,ms,sha256:hash(archive),bytes:archive.length,warnings});
  }finally{session?.close();}
}
writeFileSync(join(dest,'results.json'),JSON.stringify({host,results})+'\n',{flag:'wx'});
console.log(host,results.length,'placed pictures');
