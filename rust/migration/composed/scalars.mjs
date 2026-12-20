// A non-BMP word can send a whole paragraph outside the word
// cache's verified BMP domain. Keep the line prefix across pages.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const frame=(width,height,extra={})=>({name:'body',width:px(width),height:px(height),...extra});
const page=(id,one)=>({id,area:'trim',frames:[one]});
function sample(key,word,options={}){
  const {w=434,one=false,size=32,space,style={},custom}=options;
  const text=custom??('Wildflowers bloom as spring approaches softly. They grow along the edge of the road. Bees visit the '
    +word+' Café flowers and stop on the blue ones. ').repeat(4).trim();
  const bodyText={fontFamily:'EB Garamond',fontSize:px(size),lineHeight:px(42),
    firstLineIndent:px(0),textAlign:'left',hyphenation:{enabled:false},...style};
  if(space!==undefined)bodyText.letterSpacing=px(space);
  const pages=one?[page('p',frame(w,1720))]
    :[page('p',frame(620,126,{overflow:{continueIn:'template:q',mark:false}})),page('q',frame(w,262))];
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+text+'\n:::\n::::',resources:[],config:{
    page:{width:px(1200),height:px(1820)},layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},bodyText,pageTemplates:pages}};
}

function cases(){
  const controls=[
    ['ascii','brown'],['accent','sol'],['owl','🦉'],['music','𝄞'],['letter','𐐒'],['math','𝒜'],
    ['symbol','⚗'],['reflect','🌧'],['rocket','🚀'],['in-word','rain🦉bird'],['adjacent','🔴🟡'],
    ['flag','🇨🇦'],['joiner','👩‍🔬'],['tone','👋🏾'],['keycap','1️⃣'],['variant','☀️'],['family','👨‍👨‍👦'],
    ['mark','a\u0301'],['rtl','فريق'],['mixed','مرحبا 🦉 بك'],
  ];
  const out=controls.flatMap(([k,c])=>[sample(k,c),sample(k+'-one',c,{one:true})]);
  for(const [k,c] of controls.filter(([k])=>['owl','joiner','music','mark','ascii'].includes(k))){
    out.push(sample(k+'-plus',c,{space:.64}),sample(k+'-minus',c,{space:-.32}),
      sample(k+'-justify',c,{style:{textAlign:'justify'}}),sample(k+'-greedy',c,{style:{optimalLineBreaking:false}}));
  }
  out.push(...[345,392,420,434,460,476,544,600,620,696,851,1020].map(w=>sample('owl-'+w,'🦉',{w})));
  const plain='Wildflowers bloom as spring approaches. They grow along the edge of the road. Bees visit the yellow flowers and stop on the blue ones. '.repeat(4).trim();
  out.push(...[322,364,412,456,540,620,788,860,917,1019,1020,1021].map(w=>sample('plain-'+w,'',{w,custom:plain})));
  return out;
}
export function run(p,src,assets){ capture(p,assets,cases(),['ascii','owl','family']); }
