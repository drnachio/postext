// Public page layouts for repeated module instances (#1062, #1088,
// #1095). Every member carries a distinct source range.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const at=(x,y,to='container',edge='top-left')=>({
  anchor:{to,edge},offset:{x:px(x),y:px(y)}
});
const box=(width=683,height=935)=>({placement:{
  ...at(72,88),size:{width:px(width),height:px(height)}
}});
const slot=(name,text)=>':::frame{slot='+name+'}\n'+text+'\n:::';
const line='The valley follows the river to the sea.';
const field=(name,opts={})=>({name,...opts});
const one=(id,props={},frame={})=>({id,role:'module',frames:[field('body',frame)],...props});
const many=(id,kind,options={})=>({id,role:'module',
  frames:[field('first'),field('last')],groups:[{name:'inside',kind,frames:['first','last'],gap:px(13)}],
  ...options});
function sheet(key,group={},options={}) {
  const {defs=[one('a')],ids=['a','a','a'],names=[],words=['Ash.',line,'Fir.'],direction,
    inner=[],after,before=false,mode='horizontal-tb',spread=false,repeat}=options;
  const root={name:'track',modules:true,kind:'stack',gap:px(18),...box(),...group};
  const frames=[], blocks=[];
  if(before){
    frames.push(field('title',{placement:at(43,38),width:px(510)}));
    blocks.push(slot('title','A field guide.'));
    root.placement={...at(31,13,'#title','below'),size:{width:'fill',height:'fill'}};
  }
  for(const [i,id] of ids.entries()){
    const wordsAt=words[i % words.length];
    const def=defs.find(m=>m.id===id);
    const label=names[i]?' name="'+names[i]+'" tab="Tree 🌲 '+i+'" key=plot-'+i:'';
    const mark=(frame,j)=>slot(frame.name,(i+1)+'.'+(j+1)+' '+(j===0?wordsAt:'Field.'));
    const content=repeat?slot('body','Survey '+(i+1))+ '\n\n'+[1,2,3].map(n=>slot('item','Plot '+i+'.'+n)).join('\n\n')
      :def.frames.map(mark).join('\n\n');
    blocks.push(':::module{template="'+id+'"'+label+'}\n'+content+'\n:::');
  }
  if(after){
    frames.push(field('note',{width:px(390),placement:at(0,7,'#'+after,'below')}));
    blocks.push(slot('note','Below the group.'));
  }
  const page={id:'p',area:'trim',spread,gutter:px(54),frames,groups:[root,...inner]};
  return {key,markdown:'::::page{template=p'+(spread?' spread':'')+'}\n'+blocks.join('\n\n')+'\n::::',
    resources:[],config:{pageTemplates:[page,...defs],page:{width:px(1200),height:px(1440)},
      header:{elements:[]},footer:{elements:[]},direction,
      layout:{layoutType:'single',writingMode:mode},
      bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false},fontSize:px(26),
        lineHeight:px(32),firstLineIndent:px(0),textAlign:'left'}}};
}

export function cases(){
  const row={kind:'row'},grid={kind:'grid',columns:2,columnGap:px(14),rowGap:px(27)};
  const mix=(l,r)=>({defs:[one('a',l),one('b',r)],ids:['a','b']});
  const fixed=width=>({width:px(width)});
  const share=percent=>({width:{percent}});
  const long={...fixed(225),grow:2}, short={...fixed(105),grow:1};
  const side={...fixed(535),shrink:1}, low={...fixed(308),shrink:0.25};
  const top={name:'band',modules:true,within:'track',templates:['a'],kind:'row',gap:px(11)};
  const sub={name:'card',modules:true,within:'band',templates:['b'],kind:'stack',gap:px(7)};
  const ids=['a','b','b','c','b','a'],defs=[one('a'),one('b'),one('c')];
  const nested={ids,defs,inner:[top,sub]};
  const bounded={...box(550,152)},next={...bounded,overflow:{continueIn:'next-page'}};
  const groups=(kind,opts={})=>({defs:[many('a',kind)],...opts});
  const output=[
    sheet('stack'),sheet('implicit',{placement:undefined}),sheet('named',{}, {names:['ash','birch','pine']}),
    sheet('origin',{}, {before:true}),sheet('below',{}, {after:'track'}),
    sheet('below-implicit',{placement:undefined},{after:'track'}),
    sheet('fixed',{},mix(fixed(244),fixed(331))),sheet('percent',{},mix(share(57),share(79))),
    sheet('offset',{}, {defs:[one('a',{},{placement:at(13,17)})]}),
    sheet('row',row),sheet('equal',row,mix({},{})),
    sheet('fixed-row',row,mix(fixed(313),fixed(212))),
    sheet('grow',row,mix(long,short)),sheet('grow-fill',row,mix(long,{})),
    sheet('shrink',row,mix(side,low)),sheet('shrink-zero',row,mix(side,fixed(180))),
    sheet('fraction-row',row,mix(share(43),{})),
    sheet('grid',grid),sheet('grid-three',{...grid,columns:3},{ids:['a','a','a','a']}),
    sheet('local-stack',{},groups('stack')),sheet('local-row',{},groups('row')),
    sheet('local-grid',{},groups('grid')),
    sheet('relative',{}, {defs:[one('a',{frames:[field('first',{placement:at(21,19)}),
      field('last',{width:px(198),placement:at(7,11,'#first','below')})]})]}),
    sheet('foot',{}, {defs:[one('a',{frames:[field('first',{height:px(127)}),
      field('last',{width:px(165),height:px(36),placement:at(0,0,'container','bottom-right')})]})]}),
    sheet('repeat',{}, {defs:[one('a',{frames:[field('body'),field('item')],
      groups:[{name:'items',kind:'grid',columns:2,columnGap:px(9),rowGap:px(5),
        repeat:{frames:['item']},placement:{...at(0,11,'#body','below'),size:{width:'fill',height:'fill'}}}]})],repeat:true}),
    sheet('nested',{},nested),sheet('nested-note',{}, {...nested,after:'band'}),
    sheet('nested-grid',grid,nested),sheet('nested-row',row,{...nested,ids:['a','b','c']}),
    sheet('nested-track',{}, {...nested,inner:[top,{...sub,...grid}]}),
    sheet('runs',{}, {...nested,inner:[top,{...sub,...grid,within:'track'}]}),
    sheet('rtl',row,{direction:'rtl'}),sheet('vertical',grid,{mode:'vertical-rl'}),
    sheet('spread',grid,{spread:true}),
    sheet('clip',bounded,groups('stack')),sheet('clip-grid',{...grid,...bounded},{ids:['a','a','a','a','a','a']}),
    sheet('continued',next,{ids:['a','a','a','a','a']}),
    sheet('turn-edge',{...grid,...next},{ids:['a','a','a','a','a','a']}),
    sheet('turn-grid',{...grid,...next,...box(550,130)},{ids:['a','a','a','a','a','a','a','a']}),
    sheet('turn-bands',{...next,...box(683,140)},nested),
    sheet('turn-fixed',next,{defs:[one('a',{},{height:px(82)})],names:['first','second','third']}),
    sheet('turn-heading',next,{before:true,defs:[one('a',{},{height:px(620)})]}),
    sheet('too-tall',{...next,...box(410,21)}),
  ];
  for(const rowAlign of ['start','center','end','stretch']){
    output.push(sheet('row-'+rowAlign,{...row,rowAlign}));
    output.push(sheet('grid-'+rowAlign,{...grid,rowAlign},groups('stack')));
  }
  return output;
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['grow','nested','turn-grid'],(view,doc)=>{
    view.pages.forEach((v,i)=>{
      const modules=doc.pages[i].composed?.modules;
      if(modules) v.modules=modules.map(({name,template,configPath,rect,attrs,attrSources})=>
        ({name,template,configPath,rect,attrs,attrSources}));
    });
  });
}
