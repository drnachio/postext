// Compare served editions with PDF metadata and paint after a real Worker round trip.
// Run once per host with identical, offline static faces.
import {strict as assert} from 'node:assert';
import {readFileSync, writeFileSync, mkdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {Worker,isMainThread,parentPort} from 'node:worker_threads';
import {once} from 'node:events';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const library=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await library('postext'),fonts=await library('postext/shaping');
const b=await library('postext/bundle'),pdf=await library('postext-pdf');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await fonts.measureWithFontFiles({});
const family='Noto Sans KR',faces=new Map(),hashes={};
for(const weight of [400,700]){
  const face=readFileSync(join(resolve(process.argv[2]),weight+'-normal.ttf'));
  faces.set(weight,Uint8Array.from(face));
  hashes[weight]=createHash('sha256').update(face).digest('hex');
  fonts.noteMeasuredFace(family,weight,'normal',face);
  assert.ok(p.registerFontCoverage(family,weight,'normal',face));
}

const title='첫 번째 장',body='한지.\n',date=new Date('2026-01-01T00:00:00Z');
const header={elements:[{kind:'text',id:'custom',parity:'all',content:title,
  fontFamily:family,fontWeight:700,fontSize:{value:8,unit:'pt'},italic:false,
  placement:{anchor:{to:'container',edge:'bottom-left'},offset:{y:{unit:'pt',value:-16}},
    size:{width:'auto',height:'auto'}}}]};

function* samples(){
  const initial=[{file:'01.md',title}];
  const localized={'en':initial,'ko':initial,'zh-Hant':initial};
  for(const [key,expected,{version=29,edition='ko',locale,front,patterns,requested,chapters=initial,mode}={}] of [
    ['current','ko'],['legacy','ko',{version:null}],['explicit','es-MX',{locale:'es_mx'}],
    ['front','pt-BR',{front:'pt-BR'}],['precedence','ja',{locale:'ja',front:'de',patterns:'fr'}],
    ['hyphenation','ko',{patterns:'de'}],['english','en',{edition:'en'}],
    ['traditional','zh-Hant-TW',{edition:'zh_hant_tw'}],['host','ja',{edition:'ja',mode:'host'}],
    ['different-request','ko',{requested:'de'}],['map','zh-Hant',{chapters:localized,requested:'zh-Hant-TW'}],
    ['map-fallback','ko',{chapters:localized,requested:'de'}],
  ]){
    const markdown=front?'---\nlang: '+front+'\n---\n\n'+body:body;
    const config={locale,bodyText:{fontFamily:family,shapingLanguage:mode,
      ...(patterns?{hyphenation:{locale:patterns}}:{})},
      headings:{fontFamily:family},header,footer:{elements:[]}};
    const manifest={version:2,id:'lang',locale:edition,name:'한지',chapters,configVersion:version??undefined,config};
    for(const accessible of [true,false]){
      const name=key+(accessible?'-tagged':'-plain');
      yield {name,markdown,expected,manifest,requested,accessible,measure:name==='current-tagged'};
    }
  }
}

if(!isMainThread){
  const cache=p.createMeasurementCache();
  parentPort.on('message',({jobs,config,resources})=>{
    parentPort.postMessage(jobs.map(job=>b.layOutChapter(job,{config,resources,cache})));
  });
}else{
  const dir=process.argv[3];
  mkdirSync(dir);
  const worker=new Worker(new URL(import.meta.url),{argv:process.argv.slice(2)});
  try{
    for(const c of samples()){
      const raw=JSON.stringify(c);
      const bundle=await b.readBundle(c.manifest,async name=>{
        assert.equal(name,'01.md');return new TextEncoder().encode(c.markdown).buffer;
      },c.requested?{locale:c.requested}:{});
      const [doc]=b.buildBundle(bundle);
      const [replay]=await b.buildBundleParallel(bundle,{
        async layOutChapters(jobs){
          const response=once(worker,'message');
          worker.postMessage({jobs,config:bundle.config,resources:bundle.resources});
          return (await response)[0];
        },
      });
      assert.deepEqual(structuredClone(doc),replay);
      assert.equal(doc.pages.length,1);
      const [band]=doc.pages[0].header.blocks;
      const [line]=band.lines;
      assert.equal(line.text,title);
      const emit=d=>pdf.renderToPdf(d,{date,accessible:c.accessible,fontProvider:async (name,w,slant)=>{
        assert.equal(name,family);assert.equal(slant,'normal');
        assert.ok(faces.has(w),'unknown weight '+w);
        return faces.get(w).slice();
      }});
      const first=Buffer.from(await emit(doc));
      assert.ok(first.equals(Buffer.from(await emit(replay))),'worker output changed');
      assert.equal(JSON.stringify(c),raw);
      writeFileSync(join(dir,c.name+'.pdf'),first,{flag:'wx'});
      const ms=[];
      if(c.measure&&process.argv.includes('--measure')){
        for(let i=-5;i<101;i++){
          const before=performance.now(),bytes=await emit(doc),dt=performance.now()-before;
          if(i>=0)ms.push(dt);
          assert.ok(first.equals(Buffer.from(bytes)),'repeated PDF changed');
        }
      }
      console.log(JSON.stringify({...c,hashes,ms,bytes:first.length,text:line.text,edition:bundle.locale,
        mode:doc.config.bodyText.shapingLanguage??'document',width:line.width*72/p.documentDisplayList(doc)[0].dpi}));
    }
  }finally{await worker.terminate();}
}
