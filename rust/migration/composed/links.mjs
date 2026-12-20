// An intra-sheet chain may change shape more than once. Keep the
// authored source identical when switching between measures.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const paragraph='Going back through the small towns of the valley, the road passes the old school and crosses the river near the market.';
const longer=[paragraph,paragraph,'Summer by the river.'].join(' ');
const paragraphs=Array.from({length:6},(_,i)=>(i+1)+' '+paragraph).join('\n\n');
const marked='Here is *the long story* of the **bridge across the river** and [the map of its course](https://example.org/river) with all the towns.';
const next={overflow:{continueIn:'next-page',mark:false}};
const nums=Array.from({length:6},(_,i)=>(i+8)+'. '+paragraph).join('\n');
const steps=Array.from({length:12},(_,i)=>'Station '+i).join('  \n');
const widths={same:[510,510],narrow:[510,280],wide:[280,510],triple:[460,241,588]};

function sample(key,text,sizes,opts={}){
  const {height=126,last=1580,repeat=false,body={},extra={},target={}}=opts;
  const frames=sizes.map((w,i)=>({
    name:'slot'+i,width:px(w),height:px(i===sizes.length-1?last:height),
    placement:{anchor:{to:'container',edge:'top-left'},offset:{x:px(60+i*520),y:px(65)}},
    ...(i+1<sizes.length?{next:'slot'+(i+1)}:repeat?next:{}),...(i>0?target:{}),
  }));
  return {key,config:{page:{width:px(1820),height:px(1820)},layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},bodyText:{fontFamily:'EB Garamond',
      fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',snapToGrid:false,
      hyphenation:{enabled:false},...body},...extra,
    pageTemplates:[{id:'p',area:'trim',frames}]},resources:[],
    markdown:'::::page{template=p}\n:::frame{slot=slot0}\n'+text+'\n:::\n::::'};
}

export function cases(){
  const examples=[
    ['prose',longer],['breaks',steps],['mixed',marked+' '+paragraph],['multiple',paragraphs],
    ['one-line',longer,{height:42}],['short',longer,{last:126}],
    ['no-room',paragraph,{height:20}],['empty-tail','One.'],
    ['numbered',nums,{extra:{orderedLists:{numberWidth:'run'}}}],
    ['greedy',longer,{body:{optimalLineBreaking:false}}],
    ['greedy-mixed',marked+' '+paragraph,{body:{optimalLineBreaking:false}}],
    ['first-indent',longer,{body:{firstLineIndent:px(42)}}],
    ['justify',longer,{body:{textAlign:'justify'}}],
    ['repeat',paragraphs,{repeat:true,last:168}],
    ['direction',longer,{extra:{direction:'rtl'}}],
    ['vertical',longer,{extra:{layout:{layoutType:'single',writingMode:'vertical-rl'}}}],
    ['offsets','This river 🌿 runs past the café and under the old bridge. '+longer],
  ];
  return Object.entries(widths).flatMap(([name,sizes])=>
    examples.map(([kind,source,opts])=>sample(name+'-'+kind,source,sizes,opts)));
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['same-prose','narrow-prose','triple-repeat']);
}
