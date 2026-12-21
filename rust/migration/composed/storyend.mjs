// Terminal paragraph-container boundaries. All slots can have an
// address, even when only the first of them has words left to print.
import {capture} from './spacing.mjs';

const px=value=>({value,unit:'px'});
const pos=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
function story(key,route,{size=3,paragraph=true,explicit=false,remaining=2,
                           marked=false,decorated=false,after='',rtl=false,indent=0,label='Summer'}={}){
  const before=Array.from({length:size},(_,i)=>'Shore '+(i+1)+'.');
  let last=Array.from({length:remaining},(_,i)=>label+' '+(i+1)+'.').join('\n\n');
  if(paragraph){
    last=':::paragraphs{style=close}\n'+last+'\n:::';
  }
  const main=[...before,last].join('\n\n')+after;
  const text=explicit?':::frame{slot=body}\n'+main+'\n:::':main;
  const slot=(name,x,n)=>({name,placement:pos(x,45),width:px(359),height:px(42*n)});
  const chain=[slot('body',45,3),slot('tail',484,6),slot('spare',923,6)];
  for(let i=0;i<2;i++)chain[i].next=chain[i+1].name;
  if(!explicit)chain[0].flow=true;
  const more=[slot('again',60,4),slot('end',510,6),slot('empty',960,6)];
  more[0].flow=true;
  more[0].next='end';more[1].next='empty';
  if(route==='template'){
    chain.length=1;
    delete chain[0].next;
    chain[0].overflow={continueIn:'template:q',mark:marked};
  }else if(route==='repeat'){
    chain[1].height=px(126);
    chain[2].height=px(126);
    chain[2].overflow={continueIn:'next-page',mark:marked};
  }else if(route==='single'){
    chain.length=1;
    delete chain[0].next;
    chain[0].height=px(900);
  }
  return {key,config:{page:{width:px(1510),height:px(1900)},locale:'en',
    layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},direction:rtl?'rtl':'ltr',
    bodyText:{fontFamily:'EB Garamond',fontSize:px(30),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',
      hyphenation:{enabled:false}},
    paragraphStyles:[{id:'close',firstLineIndent:px(indent),...(decorated?{italic:true}: {})}],
    pageTemplates:[{id:'p',area:'trim',frames:chain},{id:'q',area:'trim',frames:more}]},
    resources:[],markdown:'::::page{template=p}\n'+text+'\n::::'};
}
export function cases(){
  const data=[];
  for(const name of ['single','chain','repeat','template']){
    const add=(id,o)=>data.push(story(name+'-'+id,name,o));
    const size=name==='repeat'?9:3;
    add('empty-next',{size,remaining:2});
    add('plain',{size,remaining:2,paragraph:false});
    add('one',{size,remaining:1});
    add('two',{size:size+1,remaining:4});
    add('longer',{size,remaining:7});
    add('head',{size:0,remaining:2});
    add('cross',{size:size-1,remaining:3});
    add('last',{size:size-1,remaining:1});
    add('explicit',{size,explicit:true});
    add('attributes',{size,decorated:true,indent:30});
    add('marked',{size,marked:true});
    add('followed',{size,after:'\n\nOther matters.'});
    add('mirrored',{size,rtl:true});
    add('unicode',{size,label:'Été 🍯'});
    add('linked',{size,label:'[Wind](https://example.org)'});
  }
  return data;
}
export function run(p,src,assets){
  capture(p,assets,cases(),['single-one','chain-head','repeat-last','template-empty-next']);
}
