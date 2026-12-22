// Run actual 1.x pagination with source scripts and font files.
// The output keeps both the local sheet and its physical frame.
import {strict as assert} from 'node:assert';
import {plates} from './art.mjs';
import {capture} from './capture.mjs';
import {fonts,missing,read} from './faces.mjs';

const p=await read('index');
const face='Comic Neue';
const base={
  bodyText:{fontFamily:face,hyphenation:{enabled:false}},
  captionStyle:{fontFamily:face},
  page:{sizePreset:'17x24',dpi:144},
  layout:{layoutType:'single'},
  comics:{lettering:{fontFamily:face}},
};
const daily=':::strip{split="* | * | *"}\n::panel{art=d1}\nana: Morning!\n::panel\n::panel\n:::';
const bitmap=(id,width=1000,height=1000,extra={})=>({
  id,kind:'bitmap',typeId:'figure',createdAt:0,updatedAt:0,
  bitmap:{fileId:'file-'+id,format:'png',width,height},...extra,
});
const pictures=[bitmap('d1'),bitmap('wide',3000,1000,{safeArea:{x:.3,y:0,width:.4,height:1}})];
const para=(n,name='Paragraph')=>Array.from({length:n},(_,i)=>
  name+' '+i+' lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.').join('\n\n');
const pair=attrs=>':::strip{'+attrs+'}\n::panel{art=d1}\n::panel\n:::';
const before='Before.',after='After.';
const two={layout:{layoutType:'double'}};
const over={captionStyle:{position:'above',backgroundEnabled:true,background:{hex:'#eeeeee',model:'hex'}}};
const rtl={locale:'ar',direction:'rtl',bodyText:{fontFamily:'Playpen Sans Arabic'}};
const vertical={locale:'ja',layout:{writingMode:'vertical-rl'},bodyText:{fontFamily:'Noto Sans JP'}};
function merge(add){
  return {...base,...add,...Object.fromEntries(['layout','bodyText','captionStyle','page'].map(k=>[k,{...base[k],...add[k]}]))};
}

function* controls(){
  for(const [name,parts,add={}]of [
    ['alone',[daily]],['body',[before,daily,after]],
    ['daily',['# Title',para(2),daily,para(3,'After')]],
    ['columns',[before,daily,after],two],['between',[para(3),daily,para(5,'After')],two],
    ['here',[para(3),pair('span=page'),para(40,'After')],two],
    ['span',[before,pair('span=page'),after],two],
    ['span-one',[before,pair('span=page'),after]],
    ['top',[para(3),':::strip{span=page placement=top aspect=5}\n::panel\n::panel\n::panel\n::panel\n:::',para(60,'After')],two],
    ['bottom',[para(2),pair('placement=bottom aspect=3'),para(28,'After')]],
    ['heading',[para(11),'## Comic',pair('height=9cm'),para(4,'After')],two],
    ['oversize',[before,pair('height=80cm'),after]],['forced',[before,':::pagebreak',daily,after]],
    ['rtl',['نص.',daily,'نص.'],rtl],
    ['vertical',['本文。',':::strip{split="* / * / * / *" aspect=0.25}\n::panel\n::panel\n::panel\n::panel\n:::','本文。'],vertical],
    ['portrait',['本文。',pair('width=58% aspect=.4 align=end'),'本文。'],vertical],
    ['reverse',['نص.',pair('width=60% align=start'),'نص.'],rtl],
    ['letterbox',[para(30),':::strip{aspect=0.6}\n::panel{art=wide}\n:::']],
    ['adjacent',[daily,daily,after]],['both-floats',[before,pair('placement=bottom'),daily,pair('placement=top aspect=4'),after],two],
    ['above',[before,pair('caption="Over it." width=80%'),after],over],
    ['caption',[before,pair('caption="A *quiet* morning." width=70%'),after]],
    ['narrow',[before,pair('caption="A long line of prose that must wrap across several lines." width=30% align=end'),after]],
    ['numbers',['First :ref{id="d1"}.',pair('caption="The morning." type=figure id=daily'),
      'As :ref{id="daily"} shows, and :ref{id="wide"} after it.',pair('caption="Not counted." type=nonsense'),pair('type=figure')]],
    ['caption-top',[para(2),pair('placement=top span=page width=70% caption="Floated." type=figure'),para(40,'After')],two],
    ['caption-span',[before,pair('span=page width=70% caption="At sea." type=figure id=daily'),after],two],
    ['caption-page',[before,pair('span=page width=70% caption="At sea." type=figure id=daily'),after]],
    ['caption-above',[before,pair('span=page width=70% caption="At sea." type=figure id=daily'),after],{...two,...over}],
    ['source',['---\ntitle: Tides\n---','A bird. 🐦',daily.replace('Morning!','Morning, sky!'),after]],
    ['inside',['Before.',daily.replace('Morning!','Morning, sky!'),after]],
  ])yield {key:'strip/'+name,markdown:parts.join('\n\n'),config:merge(add),resources:pictures};
  for(const align of ['start','center','end'])for(const width of ['65%','3cm'])
    yield {key:'width/'+align+'/'+width,markdown:[before,pair('align='+align+' width='+width),after].join('\n\n'),config:base,resources:pictures};
  for(const span of ['page','column'])for(const placement of ['top','bottom','auto'])
    yield {key:'float/'+span+'/'+placement,markdown:[before,pair('width=70% aspect=3 caption="In motion." span='+span+' placement='+placement),after].join('\n\n'),config:merge(two),resources:pictures};
}

// Cover placement at document boundaries, both inline directions and
// vertical captions. Vary the number of grid rows around the last cut.
function* boundaries(){
  function* cases(){
    for(const [name,add,before,after] of [
      ['ltr',{},'Before.', 'After.'],['rtl',rtl,'قبل.', 'بعد.'],
      ['rl',vertical,'前。','後。'],['lr',{...vertical,layout:{writingMode:'vertical-lr'}},'前。','後。']]){
      for(const position of ['above','below']){
        const config={...add,captionStyle:{...over.captionStyle,position}};
        for(const align of ['start','center','end'])
          yield [[name,position,align],[before,pair('align='+align+' width=40% caption="On the way." type=figure id=daily'),after],config];
        for(const place of ['bottom','top','auto'])
          yield [[name,position,place],[before,pair('placement='+place+' width=45% caption="Another day."'),after],config];
      }
    }
    for(const add of [{},two])for(const position of ['top','bottom','auto'])for(const span of ['page','column']){
      const strip=pair('placement='+position+' width=50% span='+span+' caption="Inside."');
      for(const [index,parts] of [[strip],[strip,after],[before,strip],[':::pagebreak',strip],[before,':::pagebreak',strip,after]].entries())
        yield [[add.layout?'two':'one',position,span,index],parts,add];
    }
    for(const aspect of [3,2.4,2.1,1.8,1,0.5])
      yield [['band',aspect],[pair('aspect='+aspect),pair('span=page'),after],two];
  }
  for(const [name,parts,add] of cases()){
    const input={key:'edge/'+name.join('/'),markdown:parts.join('\n\n'),config:merge(add),resources:pictures};
    // Keep the 1.x writing-mode extension and missing-script face
    // experiments independently reproducible with their own reports.
    const extension=name[0]==='lr';
    const fallback=name[0]==='rtl'&&input.markdown.includes('type=figure');
    if(process.argv.includes('--all-edges')||
       (extension ? process.argv.includes('--extension') : fallback ? process.argv.includes('--fallback') :
         process.argv.includes('--boundaries')))yield input;
    if(fallback&&process.argv.includes('--boundaries')){
      yield {...input,key:input.key.replace('/rtl/','/arabic/'),
        config:merge({...add,captionStyle:{...add.captionStyle,fontFamily:'Playpen Sans Arabic'}})};
    }
  }
}

function* newspapers(){
  for(const {text,key,settings,resources} of plates(p)){
    if(!key.startsWith('newspaper-daily-strip/'))continue;
    const {locale,direction,comics,colorPalette}=settings;
    const config=merge({...two,locale,direction,comics,colorPalette});
    const fences=text.match(/^:::strip\b.*?^:::[ \t]*$/gms);
    assert.equal(fences?.length,2,key);
    yield {key,markdown:fences.join('\n\n'),config,resources};
  }
}
function project(doc){
  const sections=[];
  const body=[];
  const pages=doc.pages.map(page=>{
    function block(b,floating){
      if(b.comic){
        const {bbox,sourceStart,sourceEnd,columnIndex,stripCaption,comic}=b;
        const lines=b.lines.map(({text,bbox,baseline})=>({text,bbox,baseline}));
        sections.push({page:page.index,column:columnIndex,floating,bbox,sheet:p.flowRectToPage(page,bbox),
          sourceStart,sourceEnd,comic,frame:p.comicBlockOnSheet(page,b).frame,lines,stripCaption});
      }else if(b.type==='paragraph'||b.type==='heading'){
        body.push([page.index,b.columnIndex,b.bbox.y,b.bbox.height,b.lines.map(l=>l.text)]);
      }
    }
    for(const c of page.columns)for(const b of c.blocks)block(b,false);
    for(const b of page.floats??[])block(b,true);
    const result={index:page.index,columns:page.columns.length,content:page.contentArea};
    if(columns)result.slots=page.columns.map(c=>({
      index:c.index,band:c.band??0,span:c.kind==='span',frame:p.flowRectToPage(page,c.bbox),
      used:c.bbox.height-c.availableHeight,
    }));
    return result;
  });
  const letters=(doc.contentWarnings??[]).filter(w=>w.kind==='comicPanelLetterbox');
  return {pages,sections,body,letters};
}
// The file-based host uses one face for the complete label. Check
// the four replacement advances independently of its reported width.
if(process.argv.includes('--fallback')){
  const {resolveFontForWasm}=await read('shaping/fontFileMeasure');
  const hb=await fonts.loadHarfBuzz();
  for(const [family,expected] of [
    ['Comic Neue',[[0,526],[0,526],[0,526],[0,526]]],
    ['Playpen Sans Arabic',[[1241,703],[1214,372],[1109,756],[1409,355]]],
  ]){
    const {faces}=resolveFontForWasm('700 16px '+family);
    assert.equal(faces.length,1);
    const [{fontId,upem}]=faces;
    assert.equal(upem,1000);
    const glyphs=['شكل','١'].flatMap(text=>hb.shape({font:fontId,upem},text,{direction:'rtl'}));
    assert.deepEqual(glyphs.map(g=>[g.gid,g.xAdvance]),expected);
  }
}
const columns=process.argv.includes('--columns');
function* selection(){
  if(columns){
    const groups=[controls(),newspapers(),boundaries()];
    for(const group of groups)for(const job of group)yield {...job,inspectColumns:true};
    return;
  }
  if(process.argv.includes('--chapters'))yield* newspapers();
  else if(process.argv.some(x=>['--all-edges','--extension','--fallback','--boundaries'].includes(x)))yield* boundaries();
  else yield* controls();
}
let index=0;
capture('strip',selection(),(_,row,time)=>{
  const {markdown,resources,config,key}=row;
  const input={markdown,resources};
  const compose=()=>p.buildDocument(input,config);
  const a=compose();
  assert(a.converged,key);
  const expected=project(a);
  assert.equal(expected.sections.length,markdown.match(/^:::strip\b/gm).length,key);
  const b=time('compose',compose);
  assert.deepEqual(project(b),expected,key);
  assert.deepEqual([...missing],[],key);
  console.log(++index,key,a.pages.length,a.iterationCount);
  return expected;
});
