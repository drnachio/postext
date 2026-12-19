// Measure the public layout API with explicit font bytes. The engine is
// independent of this maintenance tool and never runs it.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { createInterface } from 'node:readline';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const missing = new Set();
await shaping.measureWithFontFiles({ onUnmeasuredFont: font => missing.add(font) });
for (const [family,prefix] of [['EB Garamond','EBGaramond'],['Open Sans','OpenSans']]) {
  const variants = ['400','400i','700','700i'];
  if (prefix === 'OpenSans') variants.push('600');
  for (const suffix of variants) {
    const bytes = readFileSync(new URL('../../packages/postext-cli/fonts/'+prefix+'-'+suffix+'.ttf',import.meta.url));
    shaping.noteMeasuredFace(family,parseInt(suffix),suffix.endsWith('i')?'italic':'normal',bytes);
  }
}
if (process.argv[2]?.startsWith('--defaults')) {
  const defaults = p.buildDocument({markdown:'x'},{}).config;
  const target = new URL('../crates/engine/data/defaults.json',import.meta.url);
  const bytes = Object.entries(defaults).map(([k,v])=>'  '+JSON.stringify(k)+': '+JSON.stringify(v)).join(',\n');
  const data = '{\n'+bytes+'\n}\n';
  if (process.argv[2]==='--defaults-write') writeFileSync(target,data);
  else assert.equal(readFileSync(target,'utf8'),data,'defaults changed, review before porting');
  process.exit(0);
}
const base = {layout:{layoutType:'single'}, bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false}}};
const paragraph = 'The text of a short paragraph, measured from the supplied font. A paragraph must find the right breaks and fit its column. ';
const long = paragraph.repeat(6).trim();
const cases = [
  ['host','Page 1. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here.\n\n:::pagebreak\n\nPage 2. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here.',base],
  ['plain',long,base],
  ['default',long,{}],
  ['rich','One *word* changes here. This is **bold**.\n\nHere is ***another***. '+long,base],
  ['headings','# Heading\n\nOne *word* changes here. This is **bold**.\n\n## Second heading\n\nThis one works.\n\n:::pagebreak\n\nLast.',base],
  ['page-parity','# Open\n\nText.\n\n# Close\n\nMore text.',base],
  ['hyphenated',('Handwriting typography internationalization biographies necessarily demonstrates publication and monographs. ').repeat(8).trim(),{}],
  ['accents',('La tipografía es el arte de componer textos con precisión. La composición también requiere un buen equilibrio. ').repeat(5).trim(),{locale:'es',bodyText:{hyphenation:{locale:'es'}}}],
  ['soft','A long manuscript with a dis\u00adcretionary hyphen. '.repeat(8).trim(),base],
  ['compound','A well-known example of a long-enough phrase with multi-part names. '.repeat(10).trim(),base],
  ['quotes','> The book with **a quotation**.\n> It continues.\n\nOrdinary text.',base],
  ['lists','- The first\n- The second\n\n1. A title\n2. A value\n\nDone.',base],
  ['explicit-lines','The first line.  \nSecond line.\n\nNext.',base],
  ['columns',Array.from({length:24},(_,i)=>(i+1)+' '+paragraph.trim()).join('\n\n'),{}],
  ['pages',Array.from({length:24},(_,i)=>(i+1)+' '+long).join('\n\n'),base],
  ['balanced',Array.from({length:6},(_,i)=>'Paragraph '+(i+1)+'.').join('\n\n'),{}],
  ...['left','right','center','justify'].map(textAlign=>['align-'+textAlign,long,{layout:base.layout,bodyText:{textAlign}}]),
  ['narrow', long, {layout:base.layout,page:{width:{value:8,unit:'cm'},height:{value:10,unit:'cm'}},bodyText:{firstLineIndent:{value:0,unit:'em'}}}],
  ['spacing',long+'\n\nAn ending.',{layout:base.layout,bodyText:{fontSize:{value:10,unit:'pt'},lineHeight:{value:1.35,unit:'em'},paragraphSpacing:{value:6,unit:'pt'}}}],
];
const px = v=>Math.round(v*100);
const box = r=>[px(r.x),px(r.y),px(r.width),px(r.height)];
function project(result) {
  return {
    pages:result.pages.map(pg=>[px(pg.width),px(pg.height),pg.pageLabel]),
    lines:result.blocks.flatMap(b=>b.lines.map(l=>[b.pageIndex,b.columnIndex,l.text,l.sourceStart,l.sourceEnd,...box(l.bbox),px(l.baseline),!!l.hyphenated])),
    content:result.blocks.map(b=>[b.pageIndex,b.columnIndex,b.type,b.contentIndex,...box(b.bbox)]),
    spacing:result.blocks.flatMap(b=>b.lines.map(l=>[l.justifiedSpaceRatio == null? null:Math.round(l.justifiedSpaceRatio*1e6),px(l.letterSpacingPx??0)])),
  };
}
function run(id,markdown,config) {
  missing.clear();
  const t = performance.now();
  const result = p.buildDocument({markdown},config);
  const ms = performance.now() - t;
  const reference = project(result);
  console.log(JSON.stringify({id,markdown,config,reference,missing:[...missing]}));
  console.error(JSON.stringify({id,ms,lines:reference.lines.length,pages:reference.pages.length,missing:[...missing]}));
}
if (process.argv[2]==='--stdin') {
  for await (const line of createInterface({input:process.stdin})) {
    const {id,markdown,config}=JSON.parse(line);
    run(id,markdown,config);
  }
} else for(const args of cases) run(...args);
