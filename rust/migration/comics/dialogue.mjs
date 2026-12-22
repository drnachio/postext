// Stage-level controls use the unbundled output of tsconfig.build.json.
// Keep the public parser and its selected engine in the same process.
// Do not modify the packaged entry or install a segmentation polyfill.
import {strict as assert} from 'node:assert';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import {p,capture} from './capture.mjs';
import {plates} from './art.mjs';
import {matrix,adjacent} from './matrix.mjs';
import {styled} from './styled.mjs';
import {inline} from './inline.mjs';

const root=process.env.POSTEXT_LETTER_DIST;
assert(root,'set POSTEXT_LETTER_DIST to a fresh tsc output directory');
const read=name=>import(pathToFileURL(join(root,name+'.js')));
const engine=await read('knuthPlass/wasm/engine');
assert.equal(engine.activeEngineKind(),p.activeEngineKind());
const T=await read('comics/lettering/text');

const controls=[
  ['es','  **¿La luna?** *Pálida*. . . Sí—¡ven! ¡ Una más !'],
  ['fr','« Une piste »\u00a0? Encore\u202f! du feu. La rue —ici…puis'],
  ['tr','gül işi, ışık İSTANBUL groß ﬃ élève 𐐨 🌒'],
  ['el','ἡ ἀρχή, ξέρω πότε ήρθε! ΐ, ᾧ, ᾠδή, αϊτός'],
  ['de','Straße--hier! hoch-rot /rot –rot —rot. . . ..'],
  ['en','We **go** now! *Stars* and *海* ^2^ ~n~ \\* ~~~ @sun.'],
  ['ar','**سؤال**، *هنا*؟ نعم. الكلمة التالية. *stars*'],
  ['ru','И я на мосту. Что же, это ещё не всё…'],
  ['ja','やっぱり 東京。 漢字 !? … そう ！？ か...。'],
  ['ja','わたしは白い猫。あの子が来るまで待って！？？ 雨 が 降る'],
  ['ja','｜東京《とうきょう》へ :tcy[24]時、まだ… **空** と *海*。'],
  ['ja','赤い月 🌑の夜①②③ あ！？ほんと？!行こう!!!'],
  ['zh-Hans','大家 在 哪里 ? …… 继续…走。 **静静** 你好吗?'],
  ['zh-Hant','書和紙…請回家！夜色漸深，父親和母親在等你。'],
  ['zh','鬱朦朧魑魅魍魎龘靐齉龍一二三。'],
  ['ko','낮에는 달을 볼 수 없어. 그래? 한자 月光。'],
  ['en','The moon. . . over $a+b$ and **the** skyline.'],
  ['en','One\\\n  Two three.\\\n  Four... a\\_b and a\\*b'],
  ['en','A\u2028B  C\u2009D\u00a0E\u202fF\u3000G  . . .'],
  ['he','*הלילה* **عَرَبِيّ** *sky* 1234 🌍'],
];
function* entries(){
  const extra=process.argv.includes('--inline');
  if(!extra)for(const {key,text,settings} of plates(p))
    yield {key,text,locale:settings.locale,vertical:settings.writingMode==='vertical-rl'};
  for(const [i,[locale,line]] of (extra?inline:controls).entries()){
    const text='Before 🌍\n\n:::page\n::panel{#label}\nAda: '+line+'\n:::';
    yield {key:(extra?'inline/':'letter/')+i,text,locale,vertical:i%2===0};
  }
}
function segmentation(value,japanese){
  const seg=new Intl.Segmenter(japanese?'ja':'zh',{granularity:'word'});
  return Array.from(seg.segment(value),s=>[s.index+s.segment.length,!!s.isWordLike]);
}
const pairs=process.argv.includes('--matrix');
const explicit=process.argv.includes('--styled')||pairs;
const data=pairs?[...matrix()]:process.argv.includes('--adjacent')?adjacent():[...(explicit?styled():entries())];
function items(row){
  if(row.spans)return [row];
  return p.parseMarkdown(row.text).flatMap(b=>b.comic?b.comic.panels.flatMap(f=>f.items):[]);
}
capture('dialogue',data,(_,row,time)=>{
  const {locale,vertical}=row;
  const japanese=locale.split(/[-_]/)[0]==='ja';
  const styles=[
    {vertical,level:japanese?'ja-strict':'gb',style:{}},
    {vertical:!vertical,level:japanese?'ja-very-strict':'strict',
      style:{textTransform:'uppercase',doubleDash:true,dropFinalStop:false,emphasis:'preserve'}},
  ];
  const linesInChapter=items(row);
  const read=time('read',()=>linesInChapter.map(i=>T.readLetteringText(i.spans.length?i.spans:i.text,i.sourceMap)));
  if(!explicit)for(const x of read){
    assert(!x.style.some((s,k)=>x.text[k]==='\n'&&(s.bold||s.italic)),'a marked newline cannot advance the 1.x emphasis loop');
  }
  const opts=styles.map(v=>({...v,style:{fontFamily:'Postext Probe',fontSizePx:16,...v.style}}));
  const values=time('prepare',()=>opts.map(v=>read.map(x=>T.prepareText(x,v.style,{locale,vertical:v.vertical}))));
  const extract=()=>values.map((rows,i)=>rows.map(x=>T.breakPoints(x,opts[i].level,japanese)));
  const breaks=time('breaks',extract);
  const Segmenter=Intl.Segmenter;
  let simple;
  try {
    Intl.Segmenter=undefined;
    simple=time('simple',extract);
  } finally { Intl.Segmenter=Segmenter; }
  const markup=time('markup',()=>values.map(rows=>rows.map(x=>T.markupOf(x,0,x.text.length))));
  const controls=values.map((rows,i)=>rows.map((x,j)=>({prepared:x,markup:markup[i][j],
    marked:T.hasMarks(x),breaks:breaks[i][j],simple:simple[i][j]})));
  return {read,controls};
});

const lines=[];
const cjk=/[\u3000-\u303F\u3040-\u30FF\u3400-\u9FFF\uF900-\uFAFF\uFF00-\uFFEF]/;
const seen=new Set();
for(const row of data){
  const {locale}=row;
  const japanese=locale.split(/[-_]/)[0]==='ja';
  for(const i of items(row)){
    const t=T.readLetteringText(i.spans.length?i.spans:i.text,i.sourceMap);
    if(!cjk.test(t.text))continue;
    for(const vertical of [false,true]){
      const raw=T.prepareText(t,{fontFamily:'Postext Probe',fontSizePx:16},{locale,vertical}).text;
      const key=(japanese?'ja':'zh')+'-'+raw;
      if(seen.has(key))continue;
      seen.add(key);
      lines.push({key:'segment/'+lines.length,text:raw,japanese});
    }
  }
}
capture('segments',lines,(_,x,time)=>time('segment',()=>segmentation(x.text,x.japanese)));
