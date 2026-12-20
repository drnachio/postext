// Compare the declarations before box defaults and the actual text
// geometry after layout. Derive both from the same unexpanded inputs.
import { writeFileSync } from 'node:fs';
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const mm=value=>({value,unit:'mm'});
const ink=(hex,paletteId)=>({model:'hex',hex,...(paletteId?{paletteId}:{})});
const base={
  id:'reed',name:'Reed',background:ink('#bad3ad','water'),keepTogether:true,
  padding:{left:px(45),right:px(29),top:px(14),bottom:px(21)},
  body:{fontSize:px(28),lineHeight:px(42),paragraphSpacing:true,color:ink('#123b28')},
  lists:{gap:px(12),itemSpacing:px(8),color:ink('#286630')},
};
const middle={id:'bank',name:'Bank',extends:'reed',padding:{left:px(58)},body:{lineHeight:px(47)}};
const child={id:'pond',extends:'bank',background:ink('#ddebdf'),body:{color:ink('#14382d')}};
const aside=(value,style='pond')=>':::callout{type="'+style+'"}\n'+value+'\n:::';
const passage='The river runs below a stand of silver birches.\n\nThe banks are lined with reeds.';
const items='- Willow\n- Alder\n- Oak';
const tests=[
  ['independent',[base,{...base,id:'pond'}]],
  ['direct',[base,{...child,extends:'reed'}]],
  ['chain',[base,middle,child]],
  ['backwards',[child,middle,base]],
  ['partial',[base,middle,{...child,padding:{right:mm(3)}}]],
  ['zero',[base,middle,{...child,padding:{left:px(0),bottom:px(0)},keepTogether:false}]],
  ['local-name',[base,middle,{...child,name:'Mere'}]],
  ['body',[base,middle,{...child,body:{fontSize:px(34)}}]],
  ['compact',[base,middle,{...child,body:{paragraphSpacing:false}}]],
  ['ink',[{...base,background:ink('#89c088','meadow')},middle,child]],
  ['stripe',[{...base,stripe:{enabled:true,side:'left',width:px(11),color:ink('#238a59')}},middle,child]],
  ['no-stripe',[{...base,stripe:{enabled:true,side:'left',width:px(11)}},middle,{...child,stripe:{enabled:false}}]],
  ['list',[base,middle,child],items],
  ['list-gap',[base,middle,{...child,lists:{gap:px(5)}}],items],
  ['list-color',[base,middle,{...child,lists:{color:ink('#008033')}}],items],
  ['length',[{...base,padding:{...base.padding,left:{...px(35),extra:0}}},{...child,extends:'reed',padding:{left:mm(6)}}]],
  ['missing',[base,{...child,extends:'reeds'}]],
  ['broken-above',[base,{...middle,extends:'reeds'},child]],
  ['self',[base,middle,{...child,extends:'pond'}]],
  ['cycle',[base,{...middle,extends:'pond'},child]],
  ['reaches-cycle',[{...base,extends:'bank'},middle,child]],
  ['two-cycles',[child,{...middle,extends:'reed'},{...base,extends:'bank'},{id:'r',extends:'r'}]],
  ['duplicate',[base,{id:'reed',padding:{left:px(176)}},middle,child]],
  ['empty',[base,middle,{...child,extends:''}]],
  ['family',[base,{...middle,body:{fontFamily:'EB Garamond'}},child]],
  ['position',[{...base,fixed:{anchor:{to:'container',edge:'bottom-left'},offset:{x:px(9),y:px(24)}}},middle,
    {...child,fixed:{offset:{y:px(-12)}}}]],
  ['long',Array.from({length:48},(_,i)=>i===0?base:i===47?{...child,extends:'s46'}:
    {id:'s'+i,extends:i===1?'reed':'s'+(i-1),padding:{right:px(18+i)}})],
];
export function cases(){
  const output=[];
  for(const [name,calloutStyles,text=passage] of tests){
    for(const nested of [false,true]){
      const slot={name:'body',width:px(670),...(nested?{}:{style:'pond'})};
      const story=nested?aside(text)+'\n\nDownstream.':text;
      const config={calloutStyles,layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},
        pageTemplates:[{id:'p',frames:[slot]}],
        bodyText:{hyphenation:{enabled:false},fontFamily:'EB Garamond',fontSize:px(32),lineHeight:px(46),
          firstLineIndent:px(0),textAlign:'left',snapToGrid:false}};
      output.push({key:(nested?'nested-':'frame-')+name,config,resources:[],
        markdown:'::::page{template=p}\n:::frame{slot=body}\n'+story+'\n:::\n::::'});
    }
  }
  return output;
}
export function run(p,src,assets){
  const inputs=cases();
  const effective=inputs.map(({key,config})=>({
    key,styles:p.inheritCalloutStyles(config.calloutStyles),
    issues:p.collectConfigWarnings(config).filter(w=>w.kind.startsWith('calloutStyleExtends')),
  }));
  writeFileSync(assets('styles.ndjson'),effective.map(v=>JSON.stringify(v)+'\n').join(''),{flag:'wx'});
  capture(p,assets,inputs,['frame-chain','nested-list','frame-long']);
}
