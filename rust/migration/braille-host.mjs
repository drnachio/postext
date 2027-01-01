// Run against an installed build. The optional argument must be a
// new file for temporary differential records. No reference is overwritten.
import {strict as assert} from 'node:assert';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {readFileSync,openSync,writeSync,closeSync} from 'node:fs';
// A package can resolve its own exported subpaths from its own manifest.
const require=createRequire(process.env.POSTEXT_BRAILLE_MANIFEST ?? new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=name=>import(pathToFileURL(require.resolve(name)).href);
const b=await load('postext/braille');
const [destination]=process.argv.slice(2);
if(destination==='--tables'){
  const ascii=b.brailleAscii(Array.from({length:64},(_,i)=>String.fromCodePoint(i+0x2800)).join(''));
  console.log(JSON.stringify({ascii,wordsigns:b.UEB_WORDSIGNS,...b.BRAILLE_TABLES},null,2));
  process.exit(0);
}
const p=await load('postext');
const {readBundle,openBundleZip,pickBundleMeta}=await load('postext/bundle');
const backend=p.activeEngineKind();
assert.equal(backend,process.env.POSTEXT_ENGINE);
const out=destination?openSync(destination,'wx'):null;
let lines=0;
function record(v){if(out!==null)writeSync(out,JSON.stringify(v)+'\n');lines++;}
const path='docs/examples/open-bundle/lantern.postext';
const zip=openBundleZip(readFileSync(new URL('../../'+path,import.meta.url)));
const book=await readBundle(zip.manifest,zip.readFile);
const edition={chapters:book.chapters.map(({markdown,file})=>({id:file,markdown})),
  config:book.config,resources:book.resources,lang:book.config.locale??book.locale,title:pickBundleMeta(zip.manifest,book.locale).name};
const fixtures={
  capital:'The USA NASAis USA. A. XYZ A B C. 14.5,01a 20J. 2a2a3. 4000-ñ ß É Ñ àïœ, áéíóú ñüç.',
  quote:'> The “right” quote.\n\n> Another.\n\n«Un café», ¿qué? ¡sí!\n\nO’Neill’s cat.',
  emphasis:'A **word** in the *very long italic sentence*, **bold** and ***both***.\n\n# Head\n\n## Next\n\n### Lower',
  notes:'First[^n]. Again[^n]. Here[^two].\n\n[^n]: A *single* note.\n\n[^two]: Another note.',
  list:'1. First\n2. Second\n   - one\n   - two\n\nText.\n\n- [x] Yes\n- [ ] No\n\n---\n\nThe end.',
  code:'```js\nconst hello = 12;\n\n// there.\n```\n\nAfter.',
  table:'| Season | Time | Food |\n|---|---|---|\n| Winter | 17:00 | Fish |\n| Summer | 21:30 | Corn |',
  callout:'Before.\n\n:::callout{title="Hello *world*"}\nText.\n\n- More.\n:::\n\nAfter.',
  title:'---\ntitle: "Salt & Smoke"\nauthor: "A. Traveler"\n---\n\n# Chapter One\n\nA short chapter.',
  unsupported:'🎼 zażółć 👀 東京 ` — ‰ → ′ µ.\n\n:::toc\n\n:::space\n\n:::pagebreak\n\nClose.',
  flowing:('One veryveryveryverylong word and another. ').repeat(21),
  grade:'but can do every from go have just knowledge like more not people quite rather so that us very will it you as child shall this which out still and for of the with.\n\n"The" (WITH!) T x. ands.',
};
const formulae=String.raw`x|A|2|10.25|12+3|2-1|x^2+1|3x|2x+3=7|x=2|a+b=c|a-b|x_1|x_{12}|a^2+b^2=c^2|x^{n+1}|\frac{1}{2}|\frac{x}{y}|\sqrt{2}|\sqrt{x+1}|x\times y|2\cdot3|1/2|(x+3)^2|a<b|x\leq 12|x\neq 0|\alpha+\beta|\pi r^2|E=mc^2|A_1+B_2|x^2|x^3|x^2=4|x_{i}|x_1^2|4x^2+2x+6=0|a+b|x+y|x\div y|\frac{a+b}{c}|-1+2|\sqrt{x^2+y^2}|\infty|\int_0^1 x\,dx|\sum_{i=1}^{n} i|\sin x|\cos(2x)|2\pi|y=x^2+1|f(x)=x^2|x\geq y|3.14|a:b|2(1+x)`.split('|');
const input=(markdown,braille,lang='en')=>({chapters:[{id:'one.md',markdown}],braille,lang});
const settings=[{code:'ueb'},{code:'ueb',grade:2},{code:'es',grade:2},{code:'fr'}, {cellsPerLine:10,linesPerPage:5}];
const pef={date:'2025-12-01',duplex:true};
const documents=[];
for (const [key,markdown] of Object.entries(fixtures)) for(const braille of settings){
  documents.push({key,options:input(markdown,{cellsPerLine:25,linesPerPage:9,...braille})});
}
for(const lang of ['en','es-ES','fr-FR']){
  documents.push({key:'two chapters',options:{title:'Title',lang,chapters:[{id:'one.md',markdown:'# Hello\n\nThis **is** it.'},
    {id:'two.md',markdown:'# A new day\n\nWe start a new page.'}]}});
}
for(const f of formulae)documents.push({key:'nemeth',options:input('Take $'+f+'$ here.',{cellsPerLine:100,linesPerPage:5})});
documents.push({key:'display',options:input('The formula\n\n$$\nx^2+1\n$$\n\nends here.',{cellsPerLine:22})});
documents.push({key:'latex',options:input('A $x^2+1$ test.',{mathCode:'latex'},'es')});
for(const braille of settings)documents.push({key:'book',options:{...edition,braille}});
const languages=['ueb','es','fr'];
const marks=['bold','italic'];
const vocabulary=Object.keys(b.UEB_WORDSIGNS).concat(['A','b','L','ß','NFC','NASAis','A1abc','1,2.4e','9:05','‘‘Yo!’’','(A)','WHY','foo-bar','Été']);
const multibyte=Array.from({length:384},(_,i)=>String.fromCodePoint(32+i)).concat(['⠗','💫','́','☀','♥','é','e\u0301','₂','三','π','∅','𐐀']);
for(const code of languages)for(const grade of [1,2]){
  const opts={table:b.BRAILLE_TABLES[code],grade};
  for(const sample of [...multibyte,...vocabulary]){
    const pieces=[{text:sample}];
    record({test:'word',pieces,code,grade,cells:b.translatePieces(pieces,opts)});
  }
  for(const mark of marks)for(const text of vocabulary){
    const pieces=[{text:'A '},{text:text+' two of the very ',[mark]:true},{text:'words.',bold:true,italic:true}];
    record({test:'word',pieces,code,grade,cells:b.translatePieces(pieces,opts)});
  }
}
const samples={};
for(const {key,options} of documents){
  const a=await b.renderToBrf(options);
  const xml=b.brailleToPef(a,pef);
  if(b.renderToPef){
    const direct=await b.renderToPef(options,pef);
    assert.deepEqual(direct,{pef:xml,pageCount:a.pages.length,settings:a.settings,
      warnings:a.warnings,title:a.title,lang:a.lang},key);
  }
  record({test:'book',key,options:key==='book'?{path,braille:options.braille}:options,pef,
    result:{settings:a.settings,brf:a.brf,pef:xml,warnings:a.warnings,title:a.title,lang:a.lang}});
}
for(const [name,opts] of [['lantern',edition],['passages',input(Object.values(fixtures).join('\n\n'),{grade:2})],
  ['formula',input('An equation $x^2+1$.',{})]]){
  const times=[];
  for(let i=0;i<101;++i){
    const start=performance.now();
    const result=await b.renderToBrf(opts);
    const mid=performance.now();
    const xml=b.brailleToPef(result,pef);
    const end=performance.now();
    times.push([+(mid-start).toFixed(6),+(end-mid).toFixed(6),result.brf.length,Buffer.byteLength(xml),result.pages.length]);
  }
  samples[name]=times;
}
if(out!==null)closeSync(out);
console.log(JSON.stringify({version:p.POSTEXT_VERSION,backend,node:process.version,lines,books:documents.length,
  columns:['translateAndBrf','pef','brfBytes','pefBytes','pages'],samples,peakKiB:process.resourceUsage().maxRSS}));
