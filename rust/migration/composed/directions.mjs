// Public 1.x direction levels, shaping and composed lines are separate controls.
// Redirect stdout to a new file, optionally with --measure.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const load=name=>import(pathToFileURL(require.resolve(name)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
const hb=shaping.instantiateHarfBuzzSync(),fonts=new Map();
for(const [family,file] of [
  ['Latin','EBGaramond-400'],['Arabic','arabic/amiri-subset'],
  ['Hebrew','bidi/IBMPlexSansHebrew-Regular'],['Japanese','cjk/noto-serif-jp-vertical'],
]){
  const dir=family==='Latin'?'packages/postext-cli/fonts/':'packages/postext-pdf/src/__tests__/fixtures/';
  const b=readFileSync(new URL(dir+file+'.ttf',root));
  shaping.noteMeasuredFace(family,400,'normal',b);
  fonts.set(family,hb.openFont(b,b));
}
const cases=[];
function add(key,text,opts={}){
  cases.push({key,text,base:'ltr',mode:'horizontal-tb',width:720,timed:false,...opts});
}
add('latin','A line of text in Latin.');
add('japanese','あいう。あいう。 ABC あいう。',{timed:true});
add('arabic','ABC السلام one end',{timed:true});
add('hebrew','ABC שלום one end');
add('two','ABC السلام שלום end');
add('mixed','ABC السلام 本。 end',{timed:true});
add('other-order','本。 السلام ABC');
add('attached','本السلامあ');
add('hebrew-mixed','本 שלום あい');
add('joined','本 שלוםالسلام あい');
add('consecutive','本 السلام שלום あ');
add('many','あ السلام שלום 123 שלום السلام 本。',{timed:true});
add('digits','あ السلام123שלום 本。');
add('latin-switch','あ ABCالسلام12ABC 本。');
add('brackets','あ (السلام 123) שלום 本。');
add('vocalized','あ السَّلَام 本。',{timed:true});
add('hebrew-mark','本 שָׁלוֹם あ');
add('isolate','ABC \u2067السلام 123\u2069 あいう。');
add('isolate-l','本 שלום \u2066ABC 12\u2069 שלום あ');
add('explicit','本 \u202bABC שלום\u202c あ');
add('mark','ABC \u200fשלום\u200f 本。');
add('rtl-mixed','ABC السلام 本。 end',{base:'rtl',timed:true});
add('rtl-digits','あ السلام 123 שלום 本。',{base:'rtl'});
add('narrow','あいう。 السلام שלום あいう。 السلام あいう。',{width:158,timed:true});
add('wrap-words','あいう。 السلام שלום 123 ABC 本。 שלום あいう。',{width:126});
add('punctuation','あいう「السلام」あいう。あいう。',{width:157});
add('vertical-controls','あいう。 ABC 12 本。',{mode:'vertical-rl'});
for(const mode of ['vertical-rl','vertical-lr']){
  add(mode,'あいう。 السلام 123 שלום 本。',{mode,timed:mode==='vertical-rl'});
  add(mode+'-adjacent','本السلامあ',{mode});
  add(mode+'-marks','あ السَّلَام 本。',{mode});
}
const px=value=>({value,unit:'px'});
for(const example of cases){
  const {text,base,width,mode}=example;
  const vertical=mode!=='horizontal-tb';
  const page={width:px(vertical?900:width+96),height:px(vertical?width+96:900),
    margins:{top:px(48),bottom:px(48),left:px(48),right:px(48)}};
  const config={locale:'en',direction:base,page,layout:{layoutType:'single',writingMode:mode},
    header:{elements:[]},footer:{elements:[]},bodyText:{fontFamily:'Latin',fontSize:px(24),
    lineHeight:px(36),firstLineIndent:px(0),textAlign:'left',hyphenation:{enabled:false}}};
  const resolve=()=>p.resolveParagraph(text,base);
  const build=()=>p.buildDocument({markdown:text},config);
  const par=resolve();
  const levels=Array.from(p.lineLevels(par));
  const order=p.visualOrder(levels);
  const words=[];
  for(const [family,regex] of [['Arabic',/[\u0620-\u065f]+/gu],['Hebrew',/[\u0591-\u05ea]+/gu]]){
    const face=fonts.get(family);
    for(const match of text.matchAll(regex)){
      const g=hb.shape(face,match[0],{direction:'rtl'});
      assert.ok(g.every(x=>x.gid!==0));
      words.push({family,word:match[0],start:match.index,
        glyphs:g.map(x=>[x.gid,x.cluster+match.index]),
        width:g.reduce((a,x)=>a+x.xAdvance,0)*24/face.upem});
    }
  }
  const doc=build();
  const host=doc.blocks.flatMap(b=>(b.lines??[]).map(l=>({text:l.text,width:l.bbox.width,
    segments:l.segments?.map(s=>[s.text,!!s.rtl,s.width])})));
  const times={};
  if(example.timed && process.argv.includes('--measure')){
    for(const [name,fn] of Object.entries({build,resolve})){
      times[name]=[];
      for(let i=0;i<106;i++){
        const start=performance.now(),value=fn(),elapsed=performance.now()-start;
        if(i>=5)times[name].push(elapsed);
        if(name==='build')assert.equal(value.pages.length,doc.pages.length);
        else assert.deepEqual(value.levels,par.levels);
      }
    }
  }
  console.log(JSON.stringify({...example,levels,order,words,host,times}));
}
