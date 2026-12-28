// A story that jumps to a named page, on pages that also change their
// template, cross the fold and send whole modules on.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const at=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const frame=(name,x,y,width,height,opts={})=>({name,placement:at(x,y),width:px(width),height:px(height),...opts});
const slot=(name,text)=>`:::frame{slot=${name}}\n${text}\n:::`;
const line='A boat comes back when the wind drops and the tide turns. ';
const words=n=>Array.from({length:n},(_,i)=>`${i+1}. ${line}`).join('\n\n');
const prose=n=>line.repeat(n);
const on=(rule,mark=false)=>rule?{overflow:{continueIn:rule,mark}}:{};
const track=(height,rule='next-page',opts={})=>({name:'track',modules:true,kind:'stack',gap:px(18),
  placement:{...at(72,760),size:{width:px(560),height:px(height)}},...on(rule),...opts});
const cards=(n,from=1)=>Array.from({length:n},(_,i)=>
  `:::module{template="card"}\n${slot('body',`Card ${i+from}. ${i%2?line:'Fir.'}`)}\n:::`).join('\n\n');

function sheet(key,{rule='page:b',second='page:b',from={},to={},spread={},modules=4,target=2,between='',after='',
                    text=words(12),mark=false,next=false,room=150,grid=false,writing,own='',narrow=false,direction,edit}={}) {
  const wide=s=>s?{crossGutter:true}:{};
  const kind=grid?{kind:'grid',columns:2,columnGap:px(14),rowGap:px(27)}:{};
  const start=[frame('body',spread.p?900:72,90,620,210,{...wide(spread.p),...on(next?null:rule,mark),...(next?{next:'more'}:{}),...from})];
  if(next)start.push(frame('more',72,340,500,130,on(rule,mark)));
  const templates=[
    {id:'p',area:'trim',spread:!!spread.p,frames:start,groups:[track(room,'next-page',kind)]},
    {id:'q',area:'trim',spread:!!spread.q,frames:[frame('body',spread.q?880:140,120,narrow?300:560,168,{...wide(spread.q),...on(second,mark)})]},
    {id:'d',area:'trim',spread:!!spread.d,groups:[track(room+60,'next-page',kind)],
      frames:[frame('side',72,560,400,140),frame('body',spread.d?760:200,90,narrow?320:640,420,{...wide(spread.d),...on('next-page',mark),...to})]},
    {id:'m',area:'trim',frames:[frame('aside',72,90,500,400)]},
    {id:'card',role:'module',frames:[{name:'body'}]},
  ];
  edit?.(Object.fromEntries(templates.map(t=>[t.id,t])));
  const attr=s=>s?' spread':'';
  const pages=[
    `::::page{template=p id=a${attr(spread.p)}}\n${slot('body',text)}${modules?'\n\n'+cards(modules):''}\n::::`,
    between,
    `::::page{template=d id=b${attr(spread.d)}}\n${[slot('side','Keep this note.'),own&&slot('body',own),target&&cards(target,11)].filter(Boolean).join('\n\n')}\n::::`,
    after,
  ].filter(Boolean);
  return {key,markdown:pages.join('\n\n'),resources:[],config:{pageTemplates:templates,page:{width:px(1200),height:px(1440)},
    header:{elements:[]},footer:{elements:[]},...(direction?{direction}:{}),layout:{layoutType:'single',...(writing?{writingMode:writing}:{})},
    bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false},fontSize:px(26),lineHeight:px(32),firstLineIndent:px(0),textAlign:'left'}}};
}

const middle='::::page{template=m id=m}\n'+slot('aside','Between the two.')+'\n::::';
export function cases(){
  const out=[];
  const spreads={flat:{},from:{p:1},turn:{q:1},to:{d:1},'from-to':{p:1,d:1},all:{p:1,q:1,d:1}};
  for(const [name,spread] of Object.entries(spreads)){
    for(const [way,rule] of [['jump','page:b'],['named','page:b#body'],['template','template:q'],['next','next-page']]){
      out.push(sheet(`${way}-${name}`,{rule,spread}));
      out.push(sheet(`${way}-${name}-between`,{rule,spread,between:middle}));
      out.push(sheet(`${way}-${name}-long`,{rule,spread,text:words(34),modules:7,target:6}));
      out.push(sheet(`${way}-${name}-linked`,{rule,spread,text:prose(40),next:true,narrow:true}));
    }
    out.push(sheet(`flow-${name}`,{spread,between:'Before the page.',after:'After the page.',rule:'template:q'}));
    out.push(sheet(`marks-${name}`,{spread,mark:true,rule:'template:q',text:prose(50)}));
    out.push(sheet(`taken-${name}`,{spread,own:'It has a story.'}));
    // The named page has a story of its own in that frame, and modules that go on.
    out.push(sheet(`busy-${name}`,{spread,own:'It has a story.',text:words(20),target:5}));
    out.push(sheet(`busy-over-${name}`,{spread,own:'It has a story.',text:words(20),edit:t=>{t.d.overflowTemplate='q';}}));
    out.push(sheet(`chain-${name}`,{spread,rule:'template:q',second:'template:q',text:words(20)}));
    out.push(sheet(`grid-${name}`,{spread,grid:true,modules:9,target:5,between:middle}));
    out.push(sheet(`no-modules-${name}`,{spread,modules:0,target:0,rule:'template:q'}));
    out.push(sheet(`missing-${name}`,{spread,second:'page:none',rule:'template:q'}));
    out.push(sheet(`rtl-${name}`,{spread,rule:'template:q',direction:'rtl'}));
  }
  const under={anchor:{to:'#body',edge:'below'},offset:{y:px(20)}};
  const auto=t=>{t.p.frames[0]={...t.p.frames[0],height:'auto',maxHeight:px(210)};t.p.groups[0].placement={...under,size:{width:px(560),height:px(150)}};};
  const changes={
    marks:t=>{for(const f of [t.p.frames[0],t.q.frames[0]])Object.assign(f.overflow,{mark:'Go on on page {page}',fromMark:'From page {page}'});},
    shrink:t=>{t.p.frames[0].fit={preferContinue:false,minScale:0.8};},
    columns:t=>{t.p.frames[0]={...t.p.frames[0],columns:2,columnGap:px(20)};},
    two:t=>{t.d.frames[1]={...t.d.frames[1],columns:2,columnGap:px(20)};},
    auto,
    grown:t=>{t.d.frames[1]={...t.d.frames[1],height:'auto',maxHeight:px(420)};},
    fill:t=>{t.d.frames[1]={...t.d.frames[1],height:'fill',maxHeight:px(300)};},
    small:t=>{t.d.frames[1].height=px(40);},
    style:t=>{t.p.frames[0].style='box';t.d.frames[1].style='box';t.q.frames[0].style='box';},
    other:t=>{t.p.overflowTemplate='q';},
    module:t=>{t.p.frames.pop();t.card.frames=[{name:'body',height:px(50),overflow:{continueIn:'page:b#side'}}];t.d.frames[0].height=px(140);},
    stack:t=>{t.p.groups.unshift({name:'both',kind:'stack',frames:['body','foot'],gap:px(10),placement:{...at(72,90),size:{width:px(620),height:px(300)}}});
      delete t.p.frames[0].placement;t.p.frames.push({name:'foot',height:px(60)});},
  };
  for(const [name,edit] of Object.entries(changes))for(const [way,rule] of [['jump','page:b'],['template','template:q'],['next','next-page']]){
    out.push(sheet(`${name}-${way}`,{rule,edit,text:prose(28)}));
    out.push(sheet(`${name}-${way}-spread`,{rule,edit,text:words(22),spread:{q:1,d:1},between:middle}));
  }
  return out;
}
export function run(p,src,assets){capture(p,assets,cases(),[]);}
