// Separate the combinatorial search on identical measured widths from
// the full in-process width and lettering comparison. Keep all original
// candidates, including the ones the final placement does not choose.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {p,capture} from './capture.mjs';
import {plates} from './art.mjs';

const root=process.env.POSTEXT_LETTER_DIST;
assert(root,'set POSTEXT_LETTER_DIST to a fresh tsc output directory');
const read=name=>import(pathToFileURL(join(root,name+'.js')));
const engine=await read('knuthPlass/wasm/engine');
assert.equal(engine.activeEngineKind(),p.activeEngineKind());
const fonts=await read('shaping/index');
const missing=new Set();
await fonts.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const manifest=JSON.parse(readFileSync(new URL('./rank-faces.json',import.meta.url)));
for(const {family,weight,italic,path,sha256} of manifest){
  const packed=readFileSync(new URL('../../../'+path,import.meta.url));
  assert.equal(createHash('sha256').update(packed).digest('hex'),sha256,path);
  const bytes=path.endsWith('.woff2')?await fonts.decompressWoff2(packed):packed;
  assert(fonts.noteMeasuredFace(family,weight,italic?'italic':'normal',bytes),path);
}
const T=await read('comics/lettering/text');
const {shapeTextCandidates,defaultCjkLineBreak}=await read('comics/lettering/shape-text');
const {measurerFor}=await read('comics/lettering/shape-text/measure');
const {breakingOf,candidatesFor,breakings}=await read('comics/lettering/shape-text/breaks');
const {comicLetteringVertical}=await read('comics/layoutPage/letteringStyle');
const {presetLetteringStyles}=await read('comics/lettering/presets');
const {languageOf,cjkRegionOf,directionOf}=await read('hyphenation/locale');
const {designBaseDirection}=await read('design/bidiText');
const {withMeasureWritingMode}=await read('measure/vertical');

const controls=[
  ['en','Oh!'],
  ['en','Hold on, I have a question for the captain.'],
  ['en','Dots . . . and dashes—*really* fast!'],
  ['en','What if **seven** pens cost less than *five*?'],
  ['en','Look at ^2^ and ~n~ or **B** for brave.'],
  ['en','A short\\\n  **middle** line\\\n  and a final one.'],
  ['en','A\\\n  B\\\n  C\\\n  Oh!'],
  ['en','??? !!!'],
  ['en','AbsolutelyUnbreakable'],
  ['en','That was \u2067it\u2069. Off we go!'],
  ['es','¡Silencio! Vuelve al castillo enseguida.'],
  ['es','Si hay 20.000 ojos mirando, ¿qué harás?'],
  ['fr','« Une autre histoire… » — Demain, peut-être ?'],
  ['de','Straße, Tür und Zauberschlüssel!'],
  ['ru','И я на мосту. Что же, это ещё не всё…'],
  ['el','Πού είναι η γάτα μου;'],
  ['ar','سؤال، هنا؟ نعم. الكلمة التالية.'],
  ['ar','سأعود في 2024 للمرة الثانية.'],
  ['ar','هل تكفي **ثلاث** كلمات هنا؟'],
  ['ar','\u2066ABC\u2069 مرحباً 21 في بغداد.'],
  ['ja','やっぱり 東京。 漢字 !? … そう ！？ か...。'],
  ['ja','わたしは白い猫。あの子が来るまで待って！？？'],
  ['ja',':ruby[東京]{rt=とうきょう group}へ :tcy[24]時、まだ… **空** と *海*。'],
  ['ja','ちょっと待って！「何？」という声がした。'],
  ['ja','朝\\\n  雨が降る\\\n  夜。'],
  ['ja','開いた本の中に月がある…！'],
  ['zh-Hans','大家 在 哪里 ? …… 继续…走。 **静静** 你好吗?'],
  ['zh-Hant','書和紙…請回家！夜色漸深，父親和母親在等你。'],
  ['zh','一二三四五六七八九十。'],
  ['zh','明天我們再試一次，好嗎？'],
  ['ja',':ruby[灯台]{rt=とうだい group}と{嵐|あらし}が近い。'],
  ['ja','A :tcy[24]時 :sideways[PM] の :upright[空海] ですか。'],
  ['ja','A :ruby[山田]{rt=やまだ group} B :ruby[月]{rt=つき}。'],
  ['en','BOOM!'],
];
function items(text){
  return p.parseMarkdown(text).flatMap(b=>b.comic?b.comic.panels.flatMap(f=>f.items):[]);
}
function* utterances(){
  for(const [i,[locale,line]] of controls.entries()){
    const source=':::page\n::panel{#test}\nAda: '+line+'\n:::';
    const rows=items(source);
    assert.equal(rows.length,1,source);
    if(line==='BOOM!')rows[0].role='sfx';
    yield ['test/'+i,locale,rows[0],false];
    if(/^(ja|zh)/.test(locale))yield ['vertical/'+i,locale,rows[0],true];
  }
  for(const {key,text,settings} of plates(p)){
    if(!key.startsWith('episode/'))continue;
    const all=items(text).filter(i=>i.text?.trim());
    assert(all.length,key);
    const config=p.resolveComicsConfig(settings.comics,settings.locale);
    const vertical=comicLetteringVertical(config,{layout:{writingMode:settings.writingMode}},settings.locale);
    if(process.argv.includes('--episode')){
      for(const [i,item] of all.entries())yield [key+'/'+i,settings.locale,item,vertical];
    }else{
      for(const i of [0,Math.floor(all.length/2),all.length-1]){
        yield [key+'/'+i,settings.locale,all[i],vertical];
      }
    }
  }
}

function settings(locale,vertical,i,role){
  const lang=languageOf(locale);
  const fontFamily=({'ja':'Noto Sans JP','zh':'Noto Sans SC','ar':'Playpen Sans Arabic',
    'el':'Open Sans','ru':'Open Sans'})[lang]??'Comic Neue';
  const size=[13,16,19.5,23][i%4];
  const id=role==='sfx'&&fontFamily==='Comic Neue'?'sfx':
    role==='caption'?'caption':i%7===1?'shout':i%7===2?'whisper':'speech';
  const style=presetLetteringStyles({locale,fontFamily,fontSizePx:size})[id];
  if(i%4===0)style.letterSpacing=0.15;
  const em=style.fontSizePx;
  const aspect=style.aspect??(vertical?1.3:1.8);
  const cjkLineBreak=defaultCjkLineBreak(locale);
  const cjkRegion=cjkRegionOf(locale)??(lang==='ja'?'japan':'mainland');
  const opts={locale,vertical,dpi:96,aspect,cjkLineBreak,cjkRegion,mirrored:i%2===1};
  const max=vertical?style.maxColumnChars*em+0.01:Infinity;
  const narrow=Math.min(max,em*(3.25+(i%6)));
  return {style,opts,trials:[[aspect,Number.isFinite(max)?max:null],[0.83*aspect,Number.isFinite(max)?max:null],[aspect,narrow]]};
}

// Preserve each measured width with its original pair of UTF-16 indices.
// A line can end at, but cannot cross, a forced break. The initial total
// measure is still taken over the entire prepared string.
function sample([key,locale,item,vertical],i){
  const {style,opts,trials}=settings(locale,vertical,i,item.role);
  const raw=T.readLetteringText(item.spans.length?item.spans:item.text,item.sourceMap);
  const prepared=T.prepareText(raw,style,{locale,vertical});
  const japanese=languageOf(locale)==='ja';
  const base=vertical?undefined:designBaseDirection('auto',prepared.text,directionOf(locale));
  const mode=vertical?'vertical-rl':'horizontal-tb';
  return withMeasureWritingMode(mode,()=>{
    const pts=T.breakPoints(prepared,opts.cjkLineBreak,japanese);
    const m=measurerFor(prepared,style,true,base);
    const widths=[];
    const seen=new Set();
    function add(a,b){
      const k=a+'/'+b;
      if(seen.has(k))return;
      seen.add(k);
      const w=m.width(a,b);
      assert(Number.isFinite(w),key);
      widths.push([a,b,w]);
    }
    add(0,prepared.text.length);
    for(let j=0;j<pts.length;j++){
      const a=j?pts[j-1].next:0;
      for(let k=j;k<pts.length;k++){
        add(a,pts[k].end);
        if(pts[k].forced)break;
      }
    }
    return {key,locale,style,opts,trials,base,japanese,raw,prepared,pts,widths,rich:m.rich};
  },opts.cjkRegion);
}

const records=Array.from(utterances(),sample);
assert(records.filter(r=>r.prepared.style.some(m=>m.ruby)).length>=6);
const results=new Map();
capture('ranking',records,(_,row,time)=>{
  const {prepared,pts,widths,opts,style,trials,japanese}=row;
  const em=style.fontSizePx;
  const pitch=em*style.lineHeight;
  const stride=prepared.text.length+1;
  const table=new Map(widths.map(([a,b,w])=>[a*stride+b,w]));
  const measured={rich:row.rich,width(a,b){
    const value=table.get(a*stride+b);
    if(value===undefined)throw Error([row.key,a,b].join('/'));
    return value;
  }};
  const set=()=>breakingOf(prepared,pts,measured);
  const pick=(b,i)=>candidatesFor(prepared,b,em,pitch,opts.vertical,trials[i][0],trials[i][1]??Infinity,japanese?1:0.5);
  const first=time('search',()=>pick(set(),0));
  const shared=set();
  assert.deepEqual(pick(shared,0),first);
  const second=time('aspect',()=>pick(shared,1));
  const narrow=time('narrow',()=>pick(shared,2));
  results.set(row.key,first);
  return [first,second,narrow];
});
capture('typeset',records,(_,row,time)=>{
  const {prepared,style,opts}=row;
  const typeset=()=>shapeTextCandidates(prepared,style,opts,3);
  const shapes=time('full',()=>{
    breakings.delete(prepared);
    return typeset();
  });
  assert.deepEqual(time('reuse',typeset),shapes);
  const project=({lines,score,aspect,breakCost,wordCuts})=>({lines,score,aspect,breakCost,wordCuts});
  assert.deepEqual(shapes.map(project),results.get(row.key).slice(0,3).map(project),row.key);
  if(prepared.style.some(m=>m.ruby)){
    assert(shapes.length>0&&shapes.every(s=>s.rubies?.length),row.key);
  }
  return shapes;
});
assert.deepEqual([...missing],[]);
