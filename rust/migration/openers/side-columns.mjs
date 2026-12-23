// Unequal page columns in logical order. Vary the physical side,
// available measure, writing axes and role without adding local groups.
import assert from 'node:assert/strict';
import {callouts as regular} from './columns.mjs';
export {placed} from './closing-insets.mjs';

const rows=(n,first=1)=>Array.from({length:n},(_,i)=>'Bay '+(first+i)+'.').join('\n\n');
const text='The last light shone across the bay. ';
const cases=[
  ['default'],['left',{side:'left'}],['right',{side:'right'}],
  ['small',{share:18}],['large',{share:62}],['string',{share:'27.5'}],
  ['half',{share:50,gap:0}],['equal',{share:48.8}],['fraction',{share:32.75,gap:13.5}],
  ['outer',{side:'outer',mirror:true}],['inner',{side:'inner',mirror:true}],
  ['rightBook',{side:'outer',mirror:true,binding:'right'}],
  ['fixedLeft',{side:'left',mirror:true}],['fixedRight',{side:'right',mirror:true}],
  ['vertical',{side:'left',vertical:true}],['verticalBook',{side:'outer',mirror:true,vertical:true}],
];
const stories=[
  ['short',rows(23)],['wrap',Array.from({length:14},(_,i)=>text+(i+1)+'.').join('\n\n')],
  ['split',text.repeat(32).trimEnd()],
  ['note',rows(8)+'\n\nRoad[^n].\n\n'+rows(12,9)+'\n\n[^n]: At the coast.'],
];

export function* callouts(sample){
  const base=regular(sample).next().value;
  let count=0;
  for(const [name,opt={}] of cases)for(const role of ['text','floats']){
    for(const [kind,markdown] of stories){
      const config=structuredClone(base.config);
      delete config.calloutStyles;
      const {layout,page}=config;
      layout.layoutType='oneAndHalf';
      layout.sideColumnRole=role;
      if(name==='default'&&role==='text')delete layout.sideColumnRole;
      if(opt.side)layout.sideColumnSide=opt.side;
      if(opt.share!==undefined)layout.sideColumnPercent=opt.share;
      layout.gutterWidth={value:opt.gap??12,unit:'pt'};
      page.width.value=540;page.height.value=162;
      if(opt.mirror){
        page.margins.mirror=true;
        page.margins.left.value=25;page.margins.right.value=15;
      }
      if(opt.binding)page.binding=opt.binding;
      if(opt.vertical){
        layout.writingMode='vertical-rl';
        [page.width,page.height]=[page.height,page.width];
      }
      const key='side/'+name+'/'+role+'/'+kind;
      const at=kind==='split'?text.length*6:markdown.indexOf('\n\n')+2;
      const row=sample({key,markdown,resources:[],config},at,kind==='split'?'New context. ':'New context.\n\n');
      row.inspectTailbands=true;
      count++;yield row;
    }
  }
  assert.equal(count,128);
}
