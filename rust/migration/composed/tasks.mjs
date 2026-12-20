// An explicit character needs a font. A drawn square has a marker
// advance and an accessible state even when the face lacks the symbol.
import { capture } from './spacing.mjs';
import { sample, marker, markers } from './framelists.mjs';

const px=value=>({value,unit:'px'});
const text='- [ ] Draft\n- [x] Checked\n- [X] Final\n- Ordinary';
const long='- [x] This item has several lines of body text and the marker belongs to its first line only.';
function cases(){
  const both=(key,spec={},body=text)=>{
    const fixed=sample(key+'-frame',body,spec);
    const {pageTemplates,calloutStyles,...config}=fixed.config;
    return [{key,config,markdown:body,resources:[]},fixed];
  };
  const pair=(key,unordered,body)=>both(key,{unordered},body);
  return [
    ...pair('drawn',{}),
    ...pair('tiny',{bulletFontSize:px(9),fontWeight:200}),
    ...pair('large',{bulletFontSize:px(35.5),fontWeight:900}),
    ...pair('custom',{taskCheckboxChar:'[ ]',taskCheckedChar:'[x]'}),
    ...pair('hybrid',{taskCheckedChar:'X'}),
    ...pair('character',{taskBox:'character'}),
    ...pair('colored',{color:{model:'hex',hex:'#00a090'},bulletVerticalOffset:px(3)}),
    ...pair('different',{indent:px(18),gap:px(12),bulletFontSize:px(18),itemSpacing:px(4)}),
    ...pair('level',{levels:[{level:2,fontSize:px(15),fontWeight:600}]},'- A\n  - [x] B\n  - [ ] C\n- [ ] D'),
    ...pair('faces',{fontFamily:'No such face'}),
    ...both('rtl',{settings:{direction:'rtl'}}),
    ...both('vertical',{settings:{layout:{layoutType:'single',writingMode:'vertical-rl'}}}),
    sample('framed-weight',text,{lists:{bulletFontWeight:500,bulletFontSize:px(29)}}),
    sample('continuation',long,{width:360,height:105,next:{}}),
    sample('aligned',text,{frame:{columns:2,columnGap:px(32)}}),
    sample('fit',text,{height:96}),
  ];
}

function inspect(layout,document){
  markers(layout,document);
  for(const page of layout.pages)if(!page.frames){
    const body=document.blocks.filter(b=>b.pageIndex===page.index&&b.listDepth!==undefined);
    if(!body.length)throw Error('Missing document list on page '+page.index);
    page.markers=body.flatMap(marker);
    page.body=body.flatMap(b=>b.lines.map(l=>[l.text,l.sourceStart,l.sourceEnd,l.bbox,l.baseline]));
  }
}

export function run(p,src,assets){ capture(p,assets,cases(),['drawn','character','continuation'],inspect); }
