// Distinguish the group's containing area from a member's own placement.
// Test explicit positions, inherited ones and subsequent anchors.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const place=(x,y,to='container',edge='top-left')=>({
  anchor:{to,edge},offset:{x:px(x),y:px(y)},
});
const slot=(col,row=1,cols=1,rows=3)=>({grid:{col,row,cols,rows}});
const at=(x=107,y=59,width=490,height=432)=>({placement:{
  ...place(x,y),size:{width:px(width),height:height==='auto'?height:px(height)}
}});
const story=(name,text)=>':::frame{slot='+name+'}\n'+text+'\n:::';
const line='Leaves turn yellow and fall to the ground. Two weeks later the branches are bare.';
function sheet(key,group,options={}){
  const {a={},b={},spread=false,mode='horizontal-tb',binding,after,lead=line,tail='Maple and ash.',direction}=options;
  const g={name:'opening',kind:'stack',gap:px(12),frames:['a','b'],...group};
  const frames=[{name:'a',...a},{name:'b',...b}];
  const blocks=[story('a',lead),story('b',tail)];
  if(after){
    frames.push({name:'c',width:px(192),height:px(88),placement:place(0,8,'#'+after,'bottom-left')});
    blocks.push(story('c','Below.'));
  }
  const page={id:'p',area:'trim',spread,gutter:px(54),
    grid:{columns:3,rows:6,columnGap:px(32),rowGap:px(18)},frames,groups:[g]};
  return {key,markdown:'::::page{template=p'+(spread?' spread':'')+'}\n'+blocks.join('\n\n')+'\n::::',
    resources:[],config:{pageTemplates:[page],page:{width:px(1200),height:px(1440),...binding?{binding}:{}},
      header:{elements:[]},footer:{elements:[]},direction,
      layout:{layoutType:'single',writingMode:mode},
      bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false},fontSize:px(32),
        lineHeight:px(42),firstLineIndent:px(0),textAlign:'left'}}};
}

function cases(){
  const cell=slot(2,2);
  const own=at();
  const free={a:{width:px(501),placement:place(64,123)},b:{width:px(367)}};
  const fixed={a:{width:px(248)},b:{width:px(191)}};
  const fill={a:{height:'fill'},b:{height:px(100)}};
  const row={...own,kind:'row'};
  const words={lead:'A single line.',tail:'Next.'};
  const align=mode=>({...own,align:mode});
  const crossed={spread:true,a:{crossGutter:true}};
  return [
    sheet('free',{},free),sheet('free-align',{align:'end'},free),
    sheet('free-fill',{},fill),sheet('free-grow',{}, {a:{grow:1}}),
    sheet('placed',own),sheet('placed-auto',at(107,59,490,'auto')),
    sheet('placed-width',own,fixed),sheet('placed-member',own,free),
    sheet('member-pin',own,{a:{width:px(256),height:px(80),pin:true}}),
    sheet('foreign-pin',own,{a:{width:px(275),pin:true,placement:place(187,103)}}),
    sheet('fill',own,fill),sheet('cap',own,{a:{maxWidth:px(258)},b:{minWidth:px(520)}}),
    sheet('row',row,fixed),sheet('row-grow',row,{a:{width:px(191),grow:1},b:{width:px(114)}}),
    ...['start','end','center','space-between'].map(s=>sheet('align-'+s,align(s))),
    sheet('cell',cell),sheet('cell-member',cell,free),sheet('cell-frame',cell,{a:slot(1)}),
    sheet('cell-span',slot(1,3,2,2)),sheet('cell-fill',cell,fill),
    sheet('cell-after',cell,{after:'opening'}),sheet('box-after',own,{after:'opening'}),
    sheet('cell-after-frame',cell,{after:'a'}),
    sheet('member-reference',cell,{b:{placement:place(32,0,'#a')}}),
    sheet('box-reference',own,{b:{placement:place(32,0,'#opening')}}),
    sheet('cell-rtl',cell,{direction:'rtl'}),sheet('cell-vertical',cell,{...words,mode:'vertical-rl'}),
    sheet('cell-first',slot(1),{spread:true}),sheet('cell-last',slot(3),{spread:true}),
    sheet('cell-cross',cell,crossed),sheet('box-cross',at(840,47,520),crossed),
    sheet('box-right',at(1400,66),{spread:true,binding:'right'}),
    sheet('spread-vertical',slot(1,2),{...words,spread:true,mode:'vertical-rl'}),
  ];
}

export function run(p,src,assets){
  capture(p,assets,cases(),['placed','cell','cell-first']);
}
