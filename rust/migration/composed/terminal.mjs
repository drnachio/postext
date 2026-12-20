// Exercise the final receiver using the original 1.x coordinator. A
// continuation number counts generations even when a design occupies
// two physical pages. Keep the warning ranges distinct from body lines.
import { capture } from './spacing.mjs';
import { control } from './stacks.mjs';

const px=value=>({value,unit:'px'});
const at=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const words=n=>Array.from({length:n},(_,i)=>'Oak '+(i+1)).join('  \n');
const story=(id,text)=>':::frame{slot='+id+'}\n'+text+'\n:::';
const notice={mark:'Next {page}',fromMark:'Back {page}'};
const spill=(rule='next-page',marks=false)=>({overflow:{continueIn:rule,...(marks?notice:{mark:false})}});
const frame=(name,x,opts={})=>({name,width:px(490),height:px(126),placement:at(x,94),...opts});
const design=(id,frames,opts={})=>({id,area:'trim',frames,...opts});
function input(key,templates,body,prefix='',attrs=''){
  return {key,markdown:prefix+'::::page{template=p'+attrs+'}\n'+body+'\n::::',resources:[],config:{
    page:{width:px(1000),height:px(1400)},layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},bodyText:{fontFamily:'EB Garamond',
      fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',
      hyphenation:{enabled:false}},pageTemplates:templates,
  }};
}
function flowing(key,n,options={}){
  const {via='next-page',marks=false,spread=false,send,receive,afterSpread=spread,
    next='template:q',prefix='',text}=options;
  return input(key,[
    design('p',[frame('body',spread?1180:118,{...spill(via,marks),...send})],{spread}),
    design('q',[frame('leaf',afterSpread?1100:138,{...spill(next,marks),...receive})],{spread:afterSpread}),
  ],story('body',text??words(n)),prefix,spread?' spread':'');
}
function modules(key,count,extra={}){
  const group={name:'rows',modules:true,kind:'stack',gap:px(18),
    placement:{...at(72,88),size:{width:px(520),height:px(21)}},
    overflow:{continueIn:'next-page'},...extra};
  const cards=Array.from({length:count},(_,i)=>
    ':::module{template=card tab="Plot 🌲 '+i+'"}\n'+story('body','River '+(i+1)+'.')+'\n:::');
  return input(key,[design('p',[],{groups:[group]}),{id:'card',role:'module',frames:[{name:'body'}]}],cards.join('\n\n'));
}
export function cases(){
  const target={via:'template:q'};
  const pair={spread:true};
  const marks={marks:true,send:{height:px(252)},receive:{height:px(252)}};
  const sizes=[45,48,49,50,51,52,54,60,74];
  const send=n=>({n,style:spill()});
  return [
    ...sizes.map(n=>flowing('single-'+n,n)),
    ...sizes.map(n=>flowing('target-'+n,n,target)),
    ...[47,51,52,65].map(n=>flowing('spread-'+n,n,pair)),
    ...[51,52,65].map(n=>flowing('paired-target-'+n,n,{...target,...pair})),
    flowing('different',55,{...target,receive:{width:px(329)}}),
    flowing('after-blank',58,{...target,afterSpread:true,prefix:'Intro.\n\n'}),
    flowing('vanishing',51,{...target,send:{height:px(2)},receive:{height:px(126)}}),
    flowing('unbreakable',1,{...target,send:{height:px(2)},receive:{height:px(2)}}),
    flowing('no-shrink',68,{send:{fit:{shrinkText:false}}}),
    flowing('narrow-end',54,{...target,receive:{fit:{minScale:0.76}}}),
    flowing('min-scale',78,{send:{fit:{minScale:0.8}}}),
    flowing('scaled-fit',52,{send:{height:px(161)}}),
    ...[67,68,70,83].flatMap(n=>[flowing('marked-'+n,n,marks),flowing('to-marked-'+n,n,{...target,...marks})]),
    ...[48,49,51,52,59,71].map(n=>control('stack-'+n,126,[send(n)])),
    control('answer',390,[send(196),{n:0,style:{height:px(126)}}]),
    ...[15,16,17,18,19,21,32].map(n=>modules('cards-'+n,n)),
    modules('adjacent',32,{gap:px(0)}),
    modules('grid',41,{kind:'grid',columns:2,columnGap:px(14),rowGap:px(19)}),
    flowing('columns',126,{send:{columns:2,columnGap:px(24)}}),
    flowing('opening-columns',78,{...target,send:{columns:2,columnGap:px(24)}}),
  ];
}

export function run(p,src,assets){
  capture(p,assets,cases(),['single-74','to-marked-83','cards-32'],(view,doc)=>{
    view.pages.forEach((v,i)=>{
      const modules=doc.pages[i].composed?.modules;
      if(modules)v.modules=modules.map(({name,template,configPath,rect,attrs,attrSources})=>
        ({name,template,configPath,rect,attrs,attrSources}));
    });
  });
}
