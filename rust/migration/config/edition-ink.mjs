import {strict as assert} from 'node:assert';
import {readFileSync, writeFileSync, mkdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';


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

// Keep file selection, catalogue language, OpenType language and CJK
// segmentation observable independently. Pass the JSON lines to edition_ink.
const out=process.argv[3],date=new Date('2026-01-01T00:00:00Z');
mkdirSync(out);
const hb=await fonts.loadHarfBuzz();
const handles=new Map([...faces].map(([weight,bytes])=>[weight,hb.openFont(bytes,bytes)]));
function* samples(){
  const initial=[{file:'01.md',title:'한지'}];
  for(const [name,{locale,edition='ko',text='한지.',weight=400,lang,version=29,mode,
    patterns,wordBreak,requested,chapters=initial,front}={}] of [
    ['implicit'],['ko',{locale:'ko'}],['legacy',{version:null}],['explicit-host',{mode:'host'}],
    ['ja',{edition:'ja'}],['ja-declared',{locale:'ja'}],['english',{edition:'en'}],
    ['english-ko',{edition:'en',locale:'ko'}],['hyph-ko',{edition:'ja',patterns:'ko'}],
    ['hyph-de',{patterns:'de'}],['precedence',{locale:'ko',patterns:'de'}],
    ['front',{front:'ko'}],['ko-region',{locale:'ko_kr'}],
    ['selected',{requested:'ko-KR',edition:'de',chapters:{de:initial,ko:initial}}],
    ['normal',{wordBreak:'normal'}],['keep',{wordBreak:'keep-all'}],
    ['ko-normal',{locale:'ko',wordBreak:'normal'}],['host-keep',{mode:'host',wordBreak:'keep-all'}],
    ['passage',{lang:'ko'}],['passage-ja',{locale:'ko',lang:'ja'}],
    ['passage-keep',{lang:'ko',wordBreak:'keep-all'}],
    ['passage-host',{lang:'ko',wordBreak:'keep-all',mode:'host'}],
    ['latin',{text:'AV To office.'}],['latin-ko',{text:'AV To office.',locale:'ko'}],
    ['digits',{text:'12.'}],['digits-ko',{text:'12.',locale:'ko'}],
    ['mixed',{text:'한지. AV'}],['mixed-ko',{text:'한지. AV',locale:'ko'}],
    ['bold',{weight:700}],['bold-ko',{locale:'ko',weight:700}],
    ['bold-keep',{wordBreak:'keep-all',weight:700}],
    ['bold-ko-normal',{locale:'ko',wordBreak:'normal',weight:700}],
  ]){
    const markdown=(front?'---\nlang: '+front+'\n---\n\n':'')+(lang?':::paragraphs{lang='+lang+'}\n\n'+text+'\n\n:::\n':text+'\n');
    const config={locale,bodyText:{fontFamily:family,fontWeight:weight,shapingLanguage:mode,
      hyphenation:patterns?{locale:patterns}:undefined},headings:{fontFamily:family},
      cjk:wordBreak?{wordBreak}:undefined,header:{elements:[]},footer:{elements:[]}};
    const manifest={version:2,id:'ink',locale:edition,name:'한지',chapters,configVersion:version??undefined,config};
    yield JSON.parse(JSON.stringify({name,markdown,manifest,requested,weight,content:text,measure:name==='implicit'}));
  }
}

// Trace the actual advance requests, including the script and language
// handles interned by the measuring canvas. Some measurements are cached.
const languages=new Map(),scripts=new Map(),traces=[];
const proto=fonts.HarfBuzz.prototype;
const language=proto.language,script=proto.script,measure=proto.measure;
proto.language=function(tag){
  const id=language.call(this,tag);languages.set(id,tag);return id;
};
proto.script=function(tag){
  const id=script.call(this,tag);scripts.set(id,tag);return id;
};
proto.measure=function(font,text,o){
  const result=measure.call(this,font,text,o);
  if(text.includes('.')&&text.length<=14&&text!=='99.'){
    traces.push([text.slice(o.from,o.to),languages.get(o.language)??'',scripts.get(o.script)??'',result.advance]);
  }
  return result;
};
for(const c of samples()){
  const bundle=await b.readBundle(c.manifest,async name=>{
    assert.equal(name,'01.md');return new TextEncoder().encode(c.markdown).buffer;
  },c.requested?{locale:c.requested}:{});
  const build=()=>b.buildBundle(bundle,{cache:p.createMeasurementCache()})[0];
  traces.length=0;
  const doc=build(),trace=traces.slice(),line=doc.blocks[0].lines[0];
  const dpi=p.documentDisplayList(doc)[0].dpi;
  assert.equal(doc.pages.length,1);
  assert.equal(doc.blocks.length,1);
  assert.equal(doc.blocks[0].lines.length,1);
  assert.equal(line.text,c.content);
  const primary=p.shapingLanguageOf(doc.config);
  const tag=primary===undefined?'':line.segments[0].lang??primary;
  const segments=line.segments.map(s=>s.text),handle=handles.get(c.weight);
  // A raw glyph id comparison is meaningful only on the original face.
  // Record the full run and an isolated period alongside the actual VDT.
  const shape=text=>hb.shape(handle,text,{language:tag,direction:'ltr'})
      .map(g=>[g.gid,g.xAdvance]);
  const probe=shape(c.content.split(' ')[0]),period=shape('.');
  const bytes=Buffer.from(await pdf.renderToPdf(doc,{date,accessible:true,fontProvider:async (name,w,slant)=>{
    assert.equal(name,family);assert.equal(slant,'normal');
    assert.equal(w,c.weight);return faces.get(w).slice();
  }}));
  writeFileSync(join(out,c.name+'.pdf'),bytes,{flag:'wx'});
  const ms=[];
  if(c.measure&&process.argv.includes('--measure')){
    // Restore the original measurement path throughout the timed loop.
    const tracing={language:proto.language,script:proto.script,measure:proto.measure};
    Object.assign(proto,{language,script,measure});
    for(let i=-5;i<101;i++){
      const before=performance.now(),next=build(),dt=performance.now()-before;
      if(i>=0)ms.push(dt);
      assert.deepEqual(next.blocks[0].lines,doc.blocks[0].lines);
    }
    Object.assign(proto,tracing);
  }
  console.log(JSON.stringify({...c,hashes,ms,edition:bundle.locale,language:primary??'',passage:tag,
    keep:doc.config.cjk.wordBreak==='keep-all',width:line.bbox.width*72/dpi,
    segments,probe,period,trace}));
}
