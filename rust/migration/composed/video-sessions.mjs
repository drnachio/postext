// Time the old fragment projection separately from the optional video reply.
// Wall clock includes the binding and UTF-8/JSON decoding on the caller side.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {families,inlineFace} from './inline-inputs.mjs';
import {quantiles} from './reflow-inputs.mjs';

const [requests,wasm,native,binding,out,...args]=process.argv.slice(2);
if(!out)throw Error('Usage: video-sessions.mjs INPUTS WASM NODE SESSION FRESH-DIRECTORY [--legacy] [--smoke]');
const legacy=args.includes('--legacy'),smoke=args.includes('--smoke');
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const node=binding.endsWith('.node');
const lib=node?new SessionLibrary(require(resolve(binding))):await SessionLibrary.fromWasm(readFileSync(binding));
const data=file=>readFileSync(file,'utf8').trim().split('\n').map(s=>JSON.parse(s));
const input=data(requests),left=data(wasm),right=data(native);
assert.equal(input.length,51);
assert.equal(left.length,input.length);
assert.equal(right.length,input.length);
mkdirSync(out);
const face=readFileSync(inlineFace);
const asset=relative=>readFileSync(new URL(relative,import.meta.url));
const files=[['lamp.png',asset('../../../packages/postext-idml/corpus/pictures/lamp.png')],
  ['reel.mp4',asset('../../../cookbook/pendulum-lab-video-players/assets/pendulum-small.mp4')]];
const probes=['compact-empty-local','compact-poster-local','expanded-empty-watch','expanded-poster-watch','cw-empty'];
const formats=['svg','png','pdf','html','html-flow','epub','epub-fixed','docx','docx-facsimile','idml','jats'];
const stable=v=>JSON.parse(JSON.stringify(v,(_,t)=>typeof t==='number'?Math.round(t*1e5):t));

function measure(read){
  const first=read(),samples=[];
  for(let i=-5;i<(smoke?2:101);++i){
    const t=performance.now();
    const value=read();
    const dt=performance.now()-t;
    if(i>=0)samples.push(dt);
    assert.deepEqual(value,first);
  }
  return {first,ms:quantiles(samples),jsonBytes:Buffer.byteLength(JSON.stringify(first))};
}

const rows=[];
for(const [i,row] of input.entries()){
  const {key,config,resource,markdown,compact}=row;
  const preset={name:'Puerto',id:'puerto',version:1,configVersion:29,
    locale:'es',markdown:'one.md',config,resources:[resource]};
  const ref=left[i];
  assert.equal(ref.key,key);
  assert.equal(right[i].key,key);
  assert.deepEqual(ref.video,right[i].video);
  const s=lib.session();
  const states=[],published={};
  try{
    assert.equal(s.capabilities().videoArtwork===true,!legacy);
    for(const family of families)s.registerFont(face,{family});
    s.openProject([['preset.json',Buffer.from(JSON.stringify(preset))],['one.md',Buffer.from(markdown)],...files],
      {bundleMedia:compact});
    s.compose();
    for(const revision of [0,1]){
      if(revision)s.edit({chapter:0,unit:'utf8',start:0,end:4,text:'Café'});
      const page=s.page(ref.page);
      const fragment=page.fragments.findIndex(f=>f.object?.id==='ship');
      assert(fragment>=0,key);
      const {first,...plain}=measure(()=>s.fragment(ref.page,fragment));
      assert.equal(first.object.video,undefined);
      let video=null;
      if(!legacy){
        if(revision)assert.throws(()=>s.video(ref.page,fragment,0),e=>e.code==='stale-revision');
        const {first:value,...timing}=measure(()=>s.video(ref.page,fragment,revision));
        assert.deepEqual(stable(value),stable(ref.video),key);
        video=timing;
        assert.throws(()=>s.video(ref.page,9999),e=>e.code==='invalid-position');
        const line=page.fragments.findIndex(f=>!f.object);
        if(line>=0)assert.equal(s.video(ref.page,line),null);
        if(!revision&&probes.includes(key)){
          mkdirSync(join(out,key));
          for(const name of formats){
            const bytes=s.export(name,name==='svg'||name==='png'?{page:ref.page}:{});
            const label=name==='docx-facsimile'?'facsimile':name;
            writeFileSync(join(out,key,label),bytes,{flag:'wx'});
            published[label]=bytes.length;
          }
        }
      }
      states.push({page:ref.page,fragment,plain,video});
    }
  }finally{s.close();}
  rows.push({key,states,published});
}
writeFileSync(join(out,'run.json'),JSON.stringify({legacy,smoke,node,rows})+'\n',{flag:'wx'});
console.log(rows.length*2,'states,',rows.reduce((n,r)=>n+Object.keys(r.published).length,0),'exports');
