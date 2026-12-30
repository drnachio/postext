// The builds that the Sandbox asks for a book, with the documents of 1.x.
//   node record.mjs EDITION STAMP     (run.mjs calls it)
import {createHash} from 'node:crypto';
import {createWriteStream,existsSync,mkdirSync,renameSync,rmSync,writeFileSync} from 'node:fs';
import {createGzip,gzipSync} from 'node:zlib';
import {join} from 'node:path';
import {asked,handle,load,unmeasured} from './host.mjs';
import {open} from './books.mjs';
import {linesOf,sha} from './document.mjs';
import {work} from './modules.mjs';
const from=name=>load('postext-sandbox',name);
const {paginateBook}=await from('book/paginate');
const {createBookPlanner}=await from('book/pagination');
const {composeBookMemo}=await from('book/compose');
const {planContent}=await from('book/jumps');
const {buildBookChapters}=await from('book/buildBook');
const {layOutBookPrint}=await from('book/printChain');
const {withConditionsOutput}=await from('book/conditionsOutput');
const {withHyphenationLocale}=await from('controls/language/hyphenation');
const {configShapingLanguage}=await from('controls/language/measureLanguage');
const {bookVersions,coverBuildInput}=await from('cover/coverInput');
const {createLayoutService}=await from('worker/LayoutService');
const {buildColumnWidthSample,htmlViewerDpi,PADDING_PX}=await from('viewport/html/HtmlPreview/constants');
const {buildHtmlConfigOverride,hasComicPages,hasComposedPages,measureColumnWidthPx,partTitlesOf}=await from('viewport/html/HtmlPreview/configOverride');
const {pickPageGeometry,singleScrollPageWidthPx,viewerLayoutType}=await from('viewport/html/HtmlPreview/pageGeometry');
const {wholeBookAllowed}=await from('book/scope');
const {applyHtmlViewerOverrides,dimensionToPx,resolveHtmlViewerConfig,resolveLayoutConfig}=await load('postext','index');
const {buildCover}=await load('postext','production/index');

const [,,edition,stamp]=process.argv,book=await open(edition);
const {chapters,config,resources,locale,start}=book;
const dir=join(work,'cases',edition),part=dir+'.part',fonts=join(work,'cases/fonts');
rmSync(part,{recursive:true,force:true});mkdirSync(part,{recursive:true});mkdirSync(fonts,{recursive:true});

const faces=[],builds=[],rows=new Map();
const table=list=>{const at=new Map(),seen=new WeakMap();return v=>{if(seen.has(v))return seen.get(v);const key=JSON.stringify(v);if(!at.has(key)){at.set(key,list.length);list.push(v);}seen.set(v,at.get(key));return at.get(key);};};
const configs=[],lists=[],configAt=table(configs),listAt=table(lists);
const NONE=[];let stats,ms=0;
// Fonts arrive while a build waits: a build gets the ones sent before its last round.
const spy={...handle,
  registerFonts:list=>{for(const {buffer,...face} of list){const bytes=new Uint8Array(buffer),file=sha(bytes),to=join(fonts,file);
    if(!existsSync(to)){writeFileSync(`${to}.${process.pid}`,bytes);renameSync(`${to}.${process.pid}`,to);}faces.push({...face,file,before:builds.length});}
    return handle.registerFonts(list);},
  build:(c,g,o)=>handle.build(c,g,{...o,onStats:s=>{stats=s;if(!s.cached)ms+=s.totalMs;o?.onStats?.(s);}})};
const service=createLayoutService({handle:spy,fontCeilingMs:Infinity});
const zip=createGzip({level:1}),file=createWriteStream(join(part,'ref.jsonl.gz')),sum=createHash('sha256'),known=new Set();zip.pipe(file);
const first=createBookPlanner().plan(chapters,config,resources,{},start);
const inputsOf=(at,continuation)=>({plan:first.byId[chapters[at].id],continuation,markdown:chapters[at].markdown,config,resources});

/** Lay out what one mode asks, and keep it unless another mode asked the same. */
async function build(round,chapter,content,settings,{cacheKey,record=true}={}){
  ms=0;
  const doc=await service.build({clientId:'record',priority:'background',content,config:settings,cacheKey});
  const {resources:list,...rest}=content,c=configAt(settings),r=listAt(list??NONE);
  const same=JSON.stringify([rest,c,r]),row=rows.get(same);
  if(row){if(!row.rounds.includes(round))row.rounds.push(round);return doc;}
  const name=`${edition}/${chapter??'book'}/${round}`,again=builds.filter(b=>b.key.replace(/~\d+$/,'')===name).length;
  const made={key:again?`${name}~${again+1}`:name,chapter,rounds:[round],content:rest,config:c,resources:r,record:record&&chapter!==null,ms:Math.round(ms*10)/10,pages:doc.pages.length,
    ...(stats.missingFonts?{missingFonts:stats.missingFonts}:{})};
  builds.push(made);rows.set(same,made);
  const lines=linesOf(made.key,doc,known,made.record?inputsOf(chapter,content.continuation):null);
  sum.update(lines);if(!zip.write(lines))await new Promise(done=>zip.once('drain',done));
  return doc;
}
const textOf=i=>{const {markdown,metadata}=composeBookMemo(chapters,chapters[i].id);return {markdown,metadata,resources};};
const hyphenated=withHyphenationLocale(config,locale),canvas=withConditionsOutput(hyphenated,'canvas');

// The pages in the background (ChapterPaginator), then the whole book of the Canvas and Folio.
let at=0;
const laid=await paginateBook({chapters,config,effective:canvas,resources,...(start?{start}:{}),onChapter:i=>{at=i;},build:(c,g,cacheKey)=>build('paginate',at,c,g,{cacheKey})});
at=0;
const whole=await buildBookChapters({chapters,plan:laid.plan,config:canvas,rawConfig:config,resources,held:new Map(),cancelled:()=>false,build:(c,g,o)=>build('book',at++,c,g,o)});
// A chapter opened before the ones that come before it have pages.
for(const i of chapters.keys())await build('unpaginated',i,{...textOf(i),continuation:first.byId[chapters[i].id].continuation,...planContent(first.byId[chapters[i].id])},canvas);
// The PDF and EPUB tabs: the book under the condition of the output, and one chapter as the PDF asks it.
for(const output of ['pdf','epub']){
  let i=0;
  await layOutBookPrint({plan:laid.plan,chapters,resources,config:withConditionsOutput(hyphenated,output),onChapter:n=>{i=n;},build:(c,g,o)=>build(output,i,c,g,{...o,record:output==='pdf'})});
}
for(const i of chapters.keys()){const {continuation,outline,citations}=laid.plan.byId[chapters[i].id];
  await build('pdf-chapter',i,{...textOf(i),continuation,outline,...(citations?{citations}:{})},withConditionsOutput(hyphenated,'pdf'));}

// The HTML viewer in a window of this size (hooks/useRelayout.ts).
const window={width:1280,height:900};
function htmlConfig(markdown,mode){
  const own=applyHtmlViewerOverrides(config),viewer=resolveHtmlViewerConfig(own.htmlViewer),layout=resolveLayoutConfig(own.layout),dpi=htmlViewerDpi(1);
  const targetColumnPx=measureColumnWidthPx(buildColumnWidthSample(viewer.maxCharsPerLine),own.bodyText?.fontFamily??'EB Garamond',dimensionToPx(own.bodyText?.fontSize??{value:8,unit:'pt'},dpi),own.bodyText?.fontWeight??400,configShapingLanguage(own,locale),own.symbolFont);
  const single=mode==='scroll',innerViewportW=window.width-PADDING_PX*2;
  let layoutType=single?(layout.layoutType==='oneAndHalf'?'oneAndHalf':'single'):viewerLayoutType(layout.layoutType);
  const room=()=>({innerViewportW,columnGapPx:viewer.columnGap,gutterPx:dimensionToPx(layout.gutterWidth,dpi),targetColumnPx,layoutType,sideFraction:layout.sideColumnPercent/100});
  let shape=single?{pageWidthPx:singleScrollPageWidthPx(room())}:pickPageGeometry(room());
  if(layoutType==='double'&&shape.visibleColumns===1){layoutType='single';shape=pickPageGeometry(room());}
  return buildHtmlConfigOverride(own,{fontScale:1,columnMode:single?'single':'multi',pageWidthPx:shape.pageWidthPx,layoutType,viewportHeightPx:window.height,locale,optimalLineBreaking:viewer.optimalLineBreaking,partTitles:partTitlesOf(markdown),
    ...(hasComicPages(markdown)?{comicWidthPx:single?innerViewportW:shape.pageWidthPx}:{}),...(hasComposedPages(markdown)?{composedLeaf:true}:{})});
}
// A vertical book is only read by pages.
const vertical=resolveLayoutConfig(applyHtmlViewerOverrides(config).layout).writingMode==='vertical-rl';
for(const mode of vertical?['paged']:['paged','scroll']){
  for(const i of chapters.keys()){const plan=laid.plan.byId[chapters[i].id],text=textOf(i);
    await build(`html-${mode}`,i,{...text,continuation:plan.continuation,...planContent(plan)},htmlConfig(text.markdown,mode),{record:false});}
  if(wholeBookAllowed(chapters.length)){const {markdown,metadata,segments}=composeBookMemo(chapters);
    await build(`html-${mode}`,null,{markdown,metadata,resources,chapters:segments.map(({start,end})=>({start,end})),...(start?{continuation:start}:{})},htmlConfig(markdown,mode));}
}
// The sheets of each printed version.
const pages=whole.built.reduce((n,b)=>n+b.doc.pages.length,0);let covers=0;
for(const version of bookVersions(config))for(const sheet of ['cover','jacket','endpaperFront','endpaperBack']){
  const cover=buildCover(coverBuildInput({config:hyphenated,chapters,resources,coverMarkdown:book.coverMarkdown,bookPages:{},pages},version,sheet));
  if('config' in cover){covers++;await build(`cover-${version.id}-${sheet}`,null,cover.content,cover.config);}
}

zip.end();await new Promise(done=>file.on('finish',done));
// The records that the preset ships say whether this is the Sandbox.
const placed=l=>l&&JSON.stringify([l.pageCount,l.outlinePages]);
const shipped=book.layouts?chapters.filter(c=>placed(book.layouts[c.id])!==placed(laid.layouts[c.id])).length:null;
const inputs=gzipSync(JSON.stringify({edition,rawConfig:config,chapters,configs,resources:lists,faces,builds,plans:first.byId}),{level:1});
writeFileSync(join(part,'cases.json.gz'),inputs);
const info={edition,stamp,inputs:sha(inputs),sha:sum.digest('hex').slice(0,16),chapters:chapters.length,builds:builds.length,pages,covers,settled:laid.settled,shippedDiffers:shipped,
  ms:Math.round(builds.reduce((n,b)=>n+b.ms,0)),fetched:new Set(asked).size,unmeasured:[...unmeasured],peakMB:Math.round(process.resourceUsage().maxRSS/1024)};
writeFileSync(join(part,'info.json'),JSON.stringify(info));
rmSync(dir,{recursive:true,force:true});renameSync(part,dir);
console.log(JSON.stringify(info));
process.exit(info.settled&&!info.shippedDiffers?0:1);
