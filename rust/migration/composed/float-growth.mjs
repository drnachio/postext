// Compare protected source windows and the surrounding columns. This
// uses the two published 1.x builders with the same registered font bytes.
import {strict as assert} from 'node:assert';
import {capture} from '../comics/capture.mjs';
import {citations} from './paragraph-pictures.mjs';
import {designs} from '../openers/cases.mjs';

const paragraph=process.argv.includes('--paragraph');
const order=process.argv.includes('--order');
const cited=process.argv.includes('--cited');
assert(!order||cited,'--order needs --cited');
const bands=process.argv.includes('--bands');
const openers=bands||cited||paragraph||process.argv.includes('--openers');
const faces=await import(openers?'../openers/faces.mjs':'../comics/faces.mjs');
const {missing}=faces;
const p=openers?faces.p:await faces.read('index');
const face='Comic Neue';
const base={
  bodyText:{fontFamily:face,hyphenation:{enabled:false}},
  captionStyle:{fontFamily:face},
  page:{sizePreset:'17x24',dpi:144},
  layout:{layoutType:'single'},
  comics:{lettering:{fontFamily:face}},
};
const safeArea={x:.3,y:0,width:.4,height:1};
const crop={x:.125,y:.0625,width:.75,height:.875};
const two={layout:{layoutType:'double'}};
const label='Sunrise.';
const cite='Look :ref{id="wide"}.';
const pair=(n=9)=>':::strip{height='+n+'cm}\n::panel\n::panel\n:::';
const after=pair(11);
const para=n=>Array.from({length:n},(_,i)=>
  'Paragraph '+i+' '+'Words to set in a line. '.repeat(7)).join('\n\n');
const picture=(id,w,h)=>({id,kind:'bitmap',typeId:'figure',createdAt:0,updatedAt:0,
  bitmap:{fileId:'file-'+id,format:'png',width:w,height:h}});
const off={headings:{balancing:{enabled:false}}};

function* samples(){
  function sample(key,parts,spec={},over={},pictures=[]){
    const markdown=parts.join('\n\n');
    const config={...base,...over,captionStyle:{...base.captionStyle,...over.captionStyle}};
    const resources=[...pictures,{...picture('wide',3000,1000),safeArea,...spec}];
    const start=markdown.indexOf(':ref{id="wide"}');
    assert(start>=0);
    return {key,markdown,resources,config,inspectGrowth:{start,insert:'Look at the coastline. '.repeat(9)}};
  }
  for(const position of ['bottom','top','auto']){
    const opts={placement:{position}};
    for(const n of [1,3,5,7,9,10,11,12])
      yield sample('room/'+position+'/'+n,[cite,pair(n),after],opts);
    for(const [name,attr,config] of [
      ['left',{safeArea:{x:0,y:.125,width:.45,height:.75}}],
      ['right',{safeArea:{x:.5,y:.125,width:.5,height:.75}}],
      ['center',{safeArea:{x:.25,y:.25,width:.5,height:.5}}],
      ['tight',{safeArea:{x:.015,y:0,width:.97,height:1}}],
      ['whole',{safeArea:{x:0,y:0,width:1,height:1}}],
      ['none',{safeArea:undefined}],
      ['author',{crop,safeArea:undefined}],
      ['nested',{crop,safeArea:{x:.3,y:.125,width:.4,height:.75}}],
      ['above',{caption:label},{captionStyle:{position:'above'}}],
      ['bar',{caption:label},{captionStyle:{backgroundEnabled:true,background:{model:'hex',hex:'#eeeedd'}}}],
      ['note',{caption:label,note:'At low tide.'}],
      ['off',{},off],
      ['fit',{},{layout:{layoutType:'single',fitFiguresToPage:true}}],
      ['end',{placement:{position,width:.5,align:'right',captionMeasure:'body'}}],
    ])yield sample('area/'+position+'/'+name,[cite,pair(7),after],{...opts,...attr},config);
    yield sample('closing/'+position,[cite,pair(6)],opts);
    yield sample('explicit/'+position,[cite,pair(6),':::pagebreak',after],opts);
    yield sample('text/'+position,[cite,para(19)],opts);
    yield sample('paragraphs/'+position,[cite,para(6),after],opts);
    yield sample('rewind/'+position,[cite,para(3),'## Coast',after],opts);
    yield sample('multi/'+position,[cite,pair(7),after,para(2)],opts,two);
    yield sample('multi-close/'+position,[cite,pair(5),pair(7)],opts,two);
    yield sample('multi-span/'+position,[cite,pair(8),after,para(2)],{placement:{position,span:'page'}},two);
  }
  function numbered(attrs=''){
    return ':::strip{'+attrs+'}\n::panel{art=d1}\n::panel\n:::';
  }
  yield sample('strips/numbers',['First :ref{id="d1"}.',numbered('caption="The morning." type=figure id=daily'),
    'As :ref{id="daily"} shows, and :ref{id="wide"} after it.',numbered('caption="Not counted." type=nonsense'),numbered('type=figure')],
    {},{},[picture('d1',1000,1000)]);
}

// Eight real section patterns from pipeline/resources/safeArea.test.ts.
// Pin the same file face as the smaller controls on all four paths.
function* chapters(){
  const sentence='La composición tipográfica editorial exige columnas alineadas, rejilla base estable y márgenes consistentes en cada página del documento. ';
  const prose=n=>sentence.repeat(n).trim();
  const parts=['# Documento de prueba','',prose(6),''];
  for(let i=1;i<=8;i++){
    parts.push('## Sección '+i,'',prose(5),'','::resource{id="fig-'+i+'"}','',prose(4),'');
    parts.push('### Detalle '+i,'',prose(5),'',prose(3),'');
  }
  const markdown=parts.join('\n');
  const at=markdown.indexOf('::resource{id="fig-4"}');
  const start=Buffer.byteLength(markdown.slice(0,at));
  const insert=prose(2)+'\n\n';
  const config={bodyText:{fontFamily:face},captionStyle:{fontFamily:face},
    headings:{balancing:{enabled:true,maxLinesPerHeading:0,stretchAfterLists:false,
      stretchAfterFloats:false,looseParagraphs:false}}};
  for(const position of ['bottom','top','auto','here']){
    for(const flex of [false,true]){
      const key='sections/'+position+'/'+(flex?'safe':'plain');
      const resources=Array.from({length:8},(_,k)=>({
        ...picture('fig-'+(k+1),3000,2000),caption:'Figura '+(k+1)+'.',
        bitmap:{fileId:'f'+(k+1),format:'jpeg',width:3000,height:2000},
        placement:{position},...flex?{safeArea:{x:.2,y:0,width:.4,height:1}}:{},
      }));
      yield {key,markdown,resources,config,inspectGrowth:{start,insert},at};
    }
  }
}

// A release can precede the first heading, follow it, or fall
// between two headings on the same sheet. Keep the edit in the
// title across all three orders.
function* successive(row,make){
  const blocks=row.markdown.split('\n\n');
  const [art,title,body]=blocks.slice(-3);
  assert.match(art,/^::resource/);
  const chap='# Tide tables {#tables}';
  for(const [where,parts] of [
    ['first',[art,body,title,body]],
    ['after',[body,title,body,art,body]],
    ['between',[body,title,body,art,chap,body]],
  ]){
    const markdown=parts.join('\n\n');
    const at=markdown.indexOf(title)+2;
    const [lamp]=row.resources;
    for(const position of ['top','bottom','auto','here'])for(const span of ['column','page']){
      const placement={position,span};
      const key=row.key.replace(/figure\/top$/,[where,position,span].join('/'));
      const resources=[{...lamp,bitmap:{...lamp.bitmap,height:80},placement}];
      yield make({...row,key,markdown,resources},at,row.inspectGrowth.insert);
    }
  }
}

// Match the existing keeper insertion. The legacy inline input stays
// in the original matrix. Exercise paragraph placement separately
// so the frozen reference and its invalid value remain unchanged.
function* openerPictures(){
  function make(row,at,insert){
    return {...row,at,inspectGrowth:{ordinary:true,start:Buffer.byteLength(row.markdown.slice(0,at)),insert}};
  }
  for(const row of designs(make,'keepers')){
    if(!row.key.endsWith('/figure/top'))continue;
    if(cited){
      for(const sample of citations(row)){
        if(order)sample.inspectGrowth.order=true;
        yield sample;
      }
      return;
    }
    if(bands){yield* successive(row,make);continue;}
    const [lamp]=row.resources;
    for(const position of paragraph?['paragraph']:['top','bottom','auto','here','inline']){
      for(const size of [1,2,'page'])for(const height of [80,240]){
        const placement=size==='page'?{position,span:'page'}:{position,span:'column',columns:size};
        const key=row.key.replace(/top$/,[position,size,height].join('/'));
        const resources=[{...lamp,bitmap:{...lamp.bitmap,height},placement}];
        yield {...row,key,resources};
      }
    }
  }
}

function project(doc){
  const figures=[],body=[],strips=[];
  const pages=doc.pages.map(page=>{
    for(const c of page.columns)for(const b of c.blocks){
      if(openers&&b.hidden)continue; // Hidden title anchors are captured by the keeper probe.
      if(b.comic)strips.push([page.index,b.columnIndex,b.bbox]);
      else if(b.type==='paragraph'||b.type==='heading')
        body.push([page.index,b.columnIndex,b.bbox.y,b.bbox.height,b.lines.map(l=>l.text)]);
    }
    for(const b of [...page.columns.flatMap(c=>c.blocks),...page.floats??[]]){
      const rb=b.resourceBlock;
      if(!rb)continue;
      const {x,y,width,height}=rb.bodyRect;
      const lines=[...rb.captionLines,...rb.noteLines].map(l=>[l.text,l.bbox,l.baseline]);
      figures.push({id:rb.resource.id,page:page.index,column:b.columnIndex,frame:b.bbox,
        picture:{x:b.bbox.x+x,y:b.bbox.y+y,width,height},source:rb.bodySource??null,lines});
    }
    return page.columns.map(c=>({frame:c.bbox,used:c.bbox.height-c.availableHeight}));
  });
  const result={converged:doc.converged,figures,body,strips,pages};
  if(cited){
    result.anchors=doc.blocks.filter(b=>b.resourceBlock).map(b=>[b.resourceBlock.resource.id,b.sourceStart,b.sourceEnd]);
    result.warnings=(doc.contentWarnings??[]).map(w=>[w.kind,w.sourceStart??null,w.sourceEnd??null]);
    if(order){
      const last=doc.blocks.find(b=>b.lines.some(line=>line.text==='After the picture.'));
      assert(Number.isInteger(last?.contentIndex));
      result.order=doc.blocks.filter(b=>b.resourceBlock).map(b=>[b.resourceBlock.resource.id,b.contentIndex]);
      result.order.push(['after',last.contentIndex]);
    }
  }
  return result;
}

const books=process.argv.includes('--chapters');
assert(!(books&&openers));
capture('growth',openers?openerPictures():books?chapters():samples(),(_,row,time)=>{
  const {markdown,resources,config,inspectGrowth:{start,insert},key}=row;
  const at=row.at??start;
  assert.equal(Buffer.byteLength(markdown.slice(0,at)),start);
  const edited=markdown.slice(0,at)+insert+markdown.slice(at);
  const build=text=>p.buildDocument({markdown:text,resources},config);
  const check=(name,text)=>{
    const a=build(text);
    if(!a.converged)console.warn("unsettled",key,name,a.iterationCount);
    const expected=project(a);
    if(books)assert.equal(expected.figures.length,8,key);
    else if(cited){
      const expectedIds=key==='cite/note'?[]:key==='cite/pair'?['chart','lamp']:key==='cite/two'?['lamp','chart']:['lamp'];
      assert.deepEqual(expected.anchors.map(a=>a[0]),expectedIds,key);
    }
    else if(openers)assert.deepEqual(expected.figures.map(f=>f.id),['lamp'],key);
    else assert(expected.figures.some(f=>f.id==='wide'),key);
    assert.deepEqual(project(time(name,()=>build(text))),expected,key);
    assert.deepEqual([...missing],[],key);
    return expected;
  };
  return [check('compose',markdown),check('changed',edited)];
});
