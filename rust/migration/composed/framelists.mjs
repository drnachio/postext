// Compare marker ink and child line positions separately. A list can
// change the available story depth without changing the frame rectangle.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const pt=value=>({value,unit:'pt'});
const red={model:'hex',hex:'#c51021'};
const blue={model:'hex',hex:'#123460'};
const navy={model:'hex',hex:'#2f4289'};
const zero=px(0);
const pad={left:zero,right:zero,top:zero,bottom:zero};
const ol='8. One\n9. Two\n10. Three';
const ul='- One\n- Two\n- Three';
const tall=Array.from({length:7},(_,i)=>(i+1)+'. Take a sheet of paper and draw the outline of a bird.').join('\n');
const nested='- A\n  - B\n  - C\n- D';
const nestNumbers='1. A\n   1. B\n   2. C\n2. D';
const mix='1. A\n   - B\n   - C\n2. D';
const diff={ordered:{itemSpacing:pt(4)},unordered:{itemSpacing:pt(3)}};
const cover=body=>'Prologue\n\n'+body+'\n\nEpilogue';
const style=(id,lists,body={})=>({id,name:id,title:'',padding:pad,body,lists});
const members=(ordered,unordered)=>({orderedLists:{color:blue,...ordered},unorderedLists:{color:red,...unordered}});
export function sample(key,text=ol,opts={}) {
  const {ordered,unordered,lists,body,plain=false,next,settings,width=680,height=1100,frame={}}=opts;
  const first={name:'body',width:px(width),height:px(height),...(plain?{}:{style:'box'}),...frame};
  const pageTemplates=[{id:'p',area:'trim',frames:[first]}];
  if(next){
    first.overflow={continueIn:'template:q',mark:false};
    pageTemplates.push({id:'q',area:'trim',frames:[{name:'body',style:'box',width:px(width),height:px(610),...next}]});
  }
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+text+'\n:::\n::::',resources:[],
    config:{page:{width:px(1240),height:px(1660),dpi:150},layout:{layoutType:'single'},
      header:{elements:[]},footer:{elements:[]},pageTemplates,
      bodyText:{fontSize:px(32),lineHeight:px(42),fontFamily:'EB Garamond',hyphenation:{enabled:false},
        firstLineIndent:zero,textAlign:'left',paragraphSpacing:false},
      calloutStyles:[style('box',lists,body),style('tight',{gap:px(2),itemSpacing:px(1)})],
      ...members(ordered,unordered),...settings}};
}
function cases() {
  const unequal={ordered:{indent:px(19),gap:px(8),itemSpacing:px(12)},
    unordered:{indent:px(7),gap:px(13),itemSpacing:px(2)}};
  const local={indent:px(34),gap:px(17),itemSpacing:px(14)};
  const margin={marginTop:px(23),marginBottom:px(28)};
  const level={levels:[{level:2,color:navy,bulletChar:'–'}]};
  const rows=[
    sample('bare',ol,{plain:true}),sample('bare-shared',ol,{plain:true,...diff}),
    sample('bare-gap',ol,{plain:true,...unequal}),sample('unstyled-bullets',ul,{plain:true,...unequal}),
    sample('default'),sample('shared',ol,diff),sample('unequal',ol,unequal),
    sample('bullets',ul,unequal),sample('only-ordered',ol,{ordered:unequal.ordered}),
    sample('only-unordered',ol,{unordered:unequal.unordered}),
    sample('own',ol,{...unequal,lists:local}),sample('zero',ol,{...unequal,lists:{indent:zero,gap:zero,itemSpacing:zero}}),
    sample('own-bullets',ul,{lists:{...local,bulletChar:'*',color:navy}}),
    sample('own-size',ul,{lists:{bulletFontSize:px(21),bulletFontWeight:700}}),
    sample('own-size-numbers',ol,{lists:{bulletFontSize:px(21),bulletFontWeight:700}}),
    sample('number-color',ol,{lists:{color:red}}),sample('other-color',ol,{lists:{color:navy}}),
    sample('nested-preserve',nested,{unordered:level}),sample('nested-override',nested,{unordered:level,lists:{bulletChar:'*',color:blue}}),
    sample('nested-repeat',nested,{unordered:level,lists:{bulletChar:'•',color:red}}),
    sample('nested-number',nestNumbers,{...unequal,lists:local}),
    sample('mixed',mix,{...unequal,lists:local}),sample('mixed-next',ul+'\n'+ol,diff),
    sample('margins',cover(ol),{ordered:margin}),sample('margin-kind',cover(ol),{unordered:margin}),
    sample('own-margin',cover(ol),{ordered:margin,lists:{marginTop:px(7),marginBottom:px(19)}}),
    sample('own-margin-bullet',cover(ul),{lists:margin}),sample('margin-start',ol,{lists:margin}),
    sample('no-hang',tall,{width:460,ordered:{hangingIndent:false}}),
    sample('number-own',ol,{ordered:{numberFormat:'upper-roman',numberFontSize:px(25),prefix:'(',separator:')'}}),
    sample('short',ol,{ordered:{numberWidth:'item'}}),sample('start',ol,{ordered:{numberAlign:'start'}}),
    sample('shift',ol,{ordered:{numberVerticalOffset:px(4)}}),sample('shift-bullet',ul,{unordered:{bulletVerticalOffset:px(-3)}}),
    sample('box-body',ol,{body:{fontSize:px(24),lineHeight:px(33)},lists:local}),
    sample('tasks','- [ ] Open\n- [x] Done'),sample('task-text','- [ ] Open\n- [x] Done',
      {unordered:{taskBox:'character',taskCheckboxChar:'o',taskCheckedChar:'x'}}),
    sample('across',tall,{...diff,width:432,height:452,next:{}}),
    sample('across-boxes',tall,{...unequal,width:475,height:367,next:{style:'tight'}}),
    sample('across-width',tall,{lists:local,width:525,height:301,next:{width:px(417)}}),
    sample('across-number',ol,{...diff,height:100,next:{}}),
    sample('two-columns',tall,{...diff,width:1020,height:478,frame:{columns:2,columnGap:px(32)}}),
    sample('ltr',ol,{...unequal,frame:{direction:'ltr'}}),sample('rtl',ol,{...unequal,settings:{direction:'rtl'}}),
    sample('vertical',ul,{lists:local,settings:{layout:{layoutType:'single',writingMode:'vertical-rl'}}}),
  ];
  return rows;
}

export function marker(b){
  if(!b||b.bulletOffsetX===undefined)return [];
  const font=/(\d+(?:\.\d+)?)px/.exec(b.bulletFontString??'');
  return [[b.bulletText??null,b.bulletOffsetX,b.bulletY,
    b.bulletColor?.toLowerCase(),font?Number(font[1]):null,b.listDepth,b.bulletBox??null]];
}

export function markers(layout,document){
  const blocks=new Map(document.blocks.map(b=>[b.id,b]));
  for(const page of layout.pages)for(const frame of page.frames??[]){
    frame.markers=frame.content.flatMap(slot=>marker(blocks.get(slot.id)));
  }
}

export function run(p,src,assets){ capture(p,assets,cases(),['shared','own-bullets','across'],markers); }
