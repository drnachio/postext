// The physical page planner must encounter the original directive.
// Do not insert precomposed pages or supply an expected page number.
import {strict as assert} from 'node:assert';
import {plates} from './art.mjs';
import {capture} from './capture.mjs';
import {missing,read} from './faces.mjs';

const p=await read('index');
const face='Comic Neue';
const base={
  bodyText:{fontFamily:face},
  page:{sizePreset:'17x24',dpi:144},
  layout:{layoutType:'single'},
  comics:{lettering:{fontFamily:face}},
};
const art={
  id:'tower',kind:'bitmap',typeId:'figure',createdAt:0,updatedAt:0,
  bitmap:{fileId:'tower-file',format:'png',width:600,height:750},alt:'Coastal tower',
  anchors:[{id:'Alex',x:0.44,y:0.71}],
};
const one=':::page\n::panel{art=tower}\nAlex: Hi!\n:::';
const pair=':::page{spread split="25 | 50 | *" gutter=2mm}\n::panel\n::panel{art=tower}\nAlex: An evening by the sea.\n::panel\ncaption: Sunset.\n:::';
const two=':::page{split="45~55 | 55~45" dir=rtl}\n::panel{art=missing}\n::panel{art=tower focus="50% 20%"}\nAlex: Look!\n:::';
const before='Before.',after='After.',br=':::pagebreak';
const ft='---\ntitle: The tower\n---';
const right={page:{binding:'right'},comics:{readingDirection:'rtl'}};
const mirror={page:{margins:{left:{value:22,unit:'mm'},right:{value:8,unit:'mm'},mirror:true}}};
const running={comics:{runningHeads:true}};
function* controls(){
  for(const [name,parts,add={}]of [
    ['alone',[one]],['start',[one,after]],['end',[before,one]],['adjacent',[one,two]],
    ['both',[before,one,after]],['both-columns',[before,two,after],{layout:{layoutType:'double'}}],
    ['break',[one,br,two]],['around-breaks',[before,br,one,br,after]],
    ['metadata',[ft,before,one,after]],['unicode',['An island. 🐦',one,two],mirror],
    ['running',[ft,before,one,two,after],running],['right',[one,two],right],
    ['first-spread',[pair]],['first-right',[pair],right],['body-spread',[before,pair,after]],
    ['right-spread',[before,pair,after],right],['pair-sequence',[pair,pair,after],mirror],
    ['bound-pair',[one,pair,one],{...right,page:{...mirror.page,...right.page}}],
    ['folio-pair',[ft,before,pair,after],running],
    ['double-pair',[before,one,pair,after],{layout:{layoutType:'double'}}],
    ['edit-before',[ft,before,one,two,after]],['edit-after',[ft,before,one.replace('Hi!','Hi there!'),two,after]],
    ['broken',[pair.replace('25 | 50 | *','* | 2* | *')]],
    ['empty',[':::page\n::panel\n:::']],
  ]){
    const config={...base,...add,comics:{...base.comics,...add.comics},page:{...base.page,...add.page}};
    yield {key:'flow/'+name,markdown:parts.join('\n\n'),config,resources:[art]};
  }
}

function* chapters(){
  for(const {text,key,settings,resources} of plates(p)){
    if(!key.startsWith('episode/')&&!key.endsWith('/content.en.md'))continue;
    if(!text.includes(':::page')||text.includes(':::strip'))continue;
    const {locale,direction,comics,colorPalette}=settings;
    const config={...base,locale,direction,comics,colorPalette};
    yield {key,markdown:text,config,resources};
  }
}

function project(doc){
  const pages=doc.pages.map(page=>({
    index:page.index,label:page.pageLabel,number:page.pageNumberValue,
    width:page.width,height:page.height,content:page.contentArea,
    parity:!!page.blankForParity,
    header:!!page.header?.blocks.length,footer:!!page.footer?.blocks.length,
    columns:page.columns.length,
    ...(page.comic?{comic:page.comic}:{}),
  }));
  return {binding:doc.config.page.binding,pages};
}

const cases=process.argv.includes('--chapters')?[...chapters()]:[...controls()];
let index=0;
capture('book',cases,(_,row,time)=>{
  const {markdown,resources,config,key}=row;
  const input={markdown,resources};
  const compose=()=>p.buildDocument(input,config);
  const a=compose();
  assert(a.converged,key);
  const expected=project(a);
  assert(expected.pages.some(t=>t.comic),key);
  for(const page of a.pages.filter(q=>q.comic)){
    assert.equal(page.role,'comic',key);
    assert.deepEqual(page.columns.map(c=>c.blocks.length),[0],key);
  }
  const b=time('compose',compose);
  assert.deepEqual(project(b),expected,key);
  assert.deepEqual([...missing],[],key);
  console.log(++index,key,a.pages.length,a.iterationCount);
  return expected;
});
