// A named continuation can reuse a frame name, a label, a measure,
// a list face and its spacing independently of the sending page.
import { capture } from './spacing.mjs';
import { sample, markers } from './framelists.mjs';

const px=value=>({value,unit:'px'});
const text='Take a sheet of paper and draw the outline of a bird.';
const rows=(prefix,count=7,body=text)=>Array.from({length:count},(_,i)=>
  (prefix??(i+8)+'.')+' '+body).join('\n');
const base={indent:px(7),gap:px(13),itemSpacing:px(2)};
const local={indent:px(21),gap:px(2),itemSpacing:px(8)};
const options={bulletChar:'*',bulletFontSize:px(20),color:{model:'hex',hex:'#2065b1'}};
const label={position:'top-left',fontSize:px(17),height:px(29),offset:px(19),inset:px(5)};
const ownBody={fontSize:px(22),lineHeight:px(34)};
function transfer(key,o={}) {
  const {attr='',spec=label,prefix,body=rows(prefix),next={},sender={},receiver={},lists=local}=o;
  const entry=sample(key,body,{width:500,height:375,unordered:base,
    ordered:{gap:px(7),indent:px(20),itemSpacing:px(12)},...sender,
    next:{style:'tight',height:px(510),...next}});
  const [a,b]=entry.config.calloutStyles;
  Object.assign(a,{label:spec});
  Object.assign(b,{label:spec,lists,...receiver});
  entry.markdown=entry.markdown.replace('slot=body}', 'slot=body '+attr+'}');
  return entry;
}
function cases() {
  const out=[];
  for(const [name,prefix] of [['numbers',undefined],['bullets','-']]){
    const add=(key,opts)=>out.push(transfer(name+'-'+key,{prefix,...opts}));
    add('repeat',{next:{style:'box'}});
    add('spacing',{lists:{itemSpacing:px(10)}});
    add('gap',{lists:{gap:px(1)}});
    add('indent',{lists:{indent:px(28)}});
    add('tight',{});
    add('narrow',{next:{width:px(401)}});
    add('wide',{next:{width:px(780)}});
    add('color',{lists:options});
    add('body',{receiver:{body:ownBody}});
    add('bare',{next:{style:undefined}});
    add('several',{next:{height:px(200)}});
    add('mid',{body:rows(prefix,3,Array(4).fill(text).join(' '))});
    add('from-local',{sender:{lists:local},next:{style:'box'}});
  }
  const tab=(key,attr,opts)=>out.push(transfer(key,{attr,next:{style:'box'},...opts}));
  tab('tab-same','label=Stage');
  tab('tab-renamed','label=Stage',{next:{name:'next',style:'box'}});
  tab('tab-other-style','label=Stage',{next:{style:'tight'},lists:{}});
  tab('tab-joined','label=Stage',{spec:{...label,joined:true}});
  tab('tab-bottom','label=Stage',{spec:{...label,position:'bottom-left'}});
  tab('tab-title','label=Stage title=Guide');
  tab('just-title','title=Guide');
  tab('just-title-other','title=Guide',{next:{name:'next',style:'box'}});
  tab('tab-plain','label=Stage',{body:Array(12).fill('Take a sheet.').join('  \n')});
  tab('tab-across','label=Stage',{next:{style:'box',height:px(180)}});
  return out;
}
export function run(p,src,assets){
  capture(p,assets,cases(),['numbers-tight','bullets-narrow','tab-same'],markers);
}
