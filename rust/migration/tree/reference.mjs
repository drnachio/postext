// The document tree of 1.x for each case of a file, one JSON line each,
// without its configuration.
//   node reference.mjs CASES OUT
// A case with `chapters` in the place of `markdown` is a book in the language
// `locale`. A book of several chapters has the pages of all of them, counted on.
// A file `*.jsonl` has one case in each line and is set in every pinned face.
import {readFileSync,writeFileSync,appendFileSync} from 'node:fs';
import {createCiteprocEngine,STYLES,LOCALES} from '../../../packages/postext-citeproc/dist/index.js';
const published=process.argv[2].endsWith('.jsonl');
if(published)process.env.POSTEXT_RECIPE_FACES='1';else process.env.POSTEXT_FACES='cli';
const {p,load}=await import('../openers/faces.mjs');
const {bundleStart,buildBundle}=await load('bundle/index');
await p.initMathEngine();
p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
const input=readFileSync(process.argv[2],'utf8');
if(published)await p.initMusicEngine();
const cases=published?input.split('\n').filter(Boolean).map(line=>JSON.parse(line)):JSON.parse(input).cases;
writeFileSync(process.argv[3],'');
// Each chapter of 1.x is a document of its own. It counts its pages, boxes
// and blocks from the start, and has its own lists.
const PAGES=new Set(['pageIndex','toPage','continuationOf']),NAMED=new Set(['id','ownerId','blockId']);
// The anchors of a document stand by kind: titles, named pages, works,
// terms, marks of the text and the contents.
const rank=a=>a.kind==='heading'?0:a.id==='toc'?5:a.sourceStart!==undefined?4:a.id.startsWith('ref-')?2:a.id.startsWith('gls-')?3:1;
function whole(parts){
  // The count that `{bookTotalPages}` prints, of which the pages have the text.
  parts.forEach(part=>delete part.bookPageCount);
  if(parts.length===1)return parts[0];
  const pages=[],lists={};
  parts.forEach((part,chapter)=>{
    // Sheets before the first title of a chapter, where 1.x has forgotten
    // the title of the chapter before (decision 481).
    const opens=part.blocks.find(b=>b.headingLevel===1&&!b.notRunningChapter&&b.pageIndex>=0)?.pageIndex??part.pages.length;
    const titled=p=>p>=opens||part.pages.slice(p,opens).every(page=>page.blankForParity&&!page.blankForForce);
    const before=pages.length,exercise=chapter*2**24;
    // The rows of a list of contents already name the pages of the book.
    const shift=value=>{
      if(!value||typeof value!=='object')return value;
      if(Array.isArray(value))return value.map(shift);
      return Object.fromEntries(Object.entries(value).map(([key,v])=>[key,
        PAGES.has(key)&&v>=0?v+before:
        key==='tocEntry'||key==='tocPart'?v:
        key==='containerId'&&typeof v==='number'?v+1e6*chapter:
        key==='calloutPath'?v.map(n=>n+1e6*chapter):
        key==='ex'&&typeof v==='number'?v+exercise:
        NAMED.has(key)&&/^block-/.test(v)?`${v}@${chapter}`:shift(v)]));
    };
    pages.push(...part.pages.map((page,i)=>({...shift(page),index:before+i,chapter,...(chapter&&!titled(i)?{untitled:true}:{})})));
    const add=(name,list=[])=>{if(list.length)(lists[name]??=[]).push(...list);};
    for(const name of ['contentWarnings','warnings','anchors','indexMarks','partMarks'])add(name,shift(part[name])?.map(item=>name==='partMarks'?{...item,chapter}:item));
    add('pageNumberRestarts',part.pageNumberRestarts?.map(n=>n+before));
    // The boxes of its grids and of its answers are counted like it.
    for(const e of part.exercises??[])for(const g of [...e.grids??[],...e.slots??[]])if(typeof g.box==='number')g.box+=exercise;
    add('exercises',part.exercises?.map(e=>({...shift(e),id:e.id+exercise})));
    if(part.exerciseDigital)lists.exerciseDigital=part.exerciseDigital;
  });
  // A document has one place for its contents: the first list.
  const contents=lists.anchors?.find(a=>a.id==='toc');
  if(contents)lists.anchors=lists.anchors.filter(a=>a.id!=='toc'||a===contents);
  lists.anchors?.sort((a,b)=>rank(a)-rank(b));
  return {...parts[0],...lists,converged:parts.every(part=>part.converged),pages};
}
for(const {key,markdown,config,resources,start,locale,chapters} of cases){
  // 1.x stops at some settings that mean nothing.
  let tree=null,error;
  try{const {config:_,...rest}=chapters?whole(buildBundle({chapters,config,resources,locale},{cache:p.createMeasurementCache()})):p.buildDocument({markdown,resources,...(start?{continuation:bundleStart(start)}:{})},config);tree=rest;}catch(e){if(!published)throw e;error=String(e).slice(0,200);}
  appendFileSync(process.argv[3],JSON.stringify({key,tree,error})+'\n');
}
