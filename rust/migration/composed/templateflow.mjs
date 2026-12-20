// A target design owns its frame names, positions and measures.
// The unread text, source intervals and physical links come from the sender.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const place=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const frame=(name='body',width=620,height=168,x=83,y=69,extra={})=>({
  name,width:px(width),height:px(height),placement:place(x,y),...extra,
});
const sheet=(id,frames,extra={})=>({id,area:'trim',frames,...extra});
const route=(continueIn,mark=false,extra={})=>({overflow:{continueIn,mark,...extra}});
const explicit=route('template:q');
const next=route('next-page');
const send=(name='body',options=explicit,x=77,y=122)=>frame(name,620,126,x,y,options);
const passage=(name,n)=>Array.from({length:n},(_,i)=>name+' '+(i+1)).join('  \n');
const lines=n=>passage('Line',n);
const story=(id,text)=>':::frame{slot='+id+'}\n'+text+'\n:::';
function control(key,body,templates,config={}){
  return {key,markdown:'::::page{template=p}\n'+body+'\n::::',resources:[],config:{
    page:{width:px(1200),height:px(1560)},layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},bodyText:{fontFamily:'EB Garamond',
      fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',hyphenation:{enabled:false}},
    pageTemplates:templates,...config}};
}
const defaultTo=(id='q')=>({overflowTemplate:id});
const dest=(name,w,h,extra={})=>sheet('q',[frame(name,w,h,83,69,extra)]);
const direct=(key,n,t=dest(),first=send(),settings={},more=[])=>control(key,story('body',typeof n==='number'?lines(n):n),[
  sheet('p',[first],settings),t,...more]);
const z=sheet('r',[frame('body',490,252,239,288)]);
const member=(name,width,height)=>({name,...(width?{width:px(width)}:{}),...(height?{height:px(height)}:{})});
function stack(id,frames,h,extra={}){
  const group={kind:'stack',name:'tasks',frames:frames.map(f=>f.name),gap:px(12),
    placement:{...place(103,131),size:{width:px(628),height:px(h)}}};
  return sheet(id,frames,{groups:[group],...extra});
}
const answer=member('answer',null,126);
const intro=member('intro',null,94);
const section=story('intro','Introduction.');
const paragraphs='Wildflowers bloom as spring approaches. They grow along the edge of the road. Bees visit the yellow flowers and stop on the blue ones. '
  .repeat(4).trim();
function cases(){
  const pages=defaultTo();
  const other=frame('other',300,210,817,144);
  const two=(key,target,rule=explicit)=>control(key,story('left',passage('Left',9))+'\n\n'+story('body',lines(8)),
    [sheet('p',[send('left'),send('body',rule,662,94)]),target,z]);
  const stacked=(key,n,target=stack('q',[member('body'),answer],390),rule=next)=>
    control(key,section+'\n\n'+story('body',lines(n)),[stack('p',[intro,{name:'body',...rule}],290,pages),target]);
  const chained=(key,frames)=>control(key,story('body',lines(16)),[
    sheet('p',[frame('body',620,126,77,122,{next:'mid'}),send('mid',explicit,80,265)]),sheet('q',frames)]);
  return [
    ...[1,3,4,5,7,10,14,22].map(n=>direct('explicit-'+n,n)),
    ...[2,4,7,8,13,22].map(n=>direct('default-'+n,n,dest(),send('body',next),pages)),
    direct('same',13,dest(),send('body',route('template:p'))),
    direct('flow',10,sheet('q',[other,frame('flow',640,192,42,317,{flow:true})])),
    direct('first-free',12,sheet('q',[other,frame('rest')])),
    direct('prefer-name',12,sheet('q',[{...other,flow:true},frame()])),
    direct('explicit-over-default',16,dest(),send(),defaultTo('r'),[z]),
    direct('alternate',18,dest('body',620,168,route('template:r')),send(),{},[z]),
    direct('inherited-default',16,sheet('q',[frame()],defaultTo('r')),send('body',next),pages,[z]),
    direct('inherited-explicit',16,sheet('q',[frame()],defaultTo('r')),send(),{},[z]),
    direct('change-of-name',17,dest('chapter',518,219,route('template:r')),send(),{},[z]),
    direct('unavailable',10,dest(),send('body',route('template:absent'))),
    direct('tiny',9,dest('body',620,34)),
    direct('tiny-opener',9,dest(),frame('body',620,23,104,121,explicit)),
    direct('mark',15,dest('body',620,252),frame('body',620,210,82,119,route('template:q','Continued'))),
    direct('from-mark',13,dest('body',620,252),frame('body',620,168,82,119,route('template:q','Next',{fromMark:'Further'}))),
    direct('narrow',paragraphs,dest('body',420,294)),
    direct('wide',paragraphs,dest('body',1020,168)),
    direct('short-paragraphs',paragraphs.split('. ').join('.\n\n'),dest('body',498,306)),
    direct('hyphen',paragraphs.replaceAll('yellow','🦉 Café').replaceAll('approaches','approaches softly'),dest('notes',434,262)),
    direct('new-page-size',12,sheet('q',[frame()],{page:{width:px(1050),height:px(1310)}})),
    direct('side',18,sheet('q',[frame()],{variants:{verso:{frames:[{name:'body',placement:place(232,155)}]}}})),
    two('both',sheet('q',[frame('body'),frame('left',318,242,721,74)])),
    two('same-receiver',dest('body',620,294)),
    two('both-fallback',sheet('q',[frame('story'),frame('notes',318,219,790,110,{flow:true})])),
    two('different',dest(),route('template:r')),
    stacked('answer',16),stacked('answer-short',9),stacked('answer-long',25),
    stacked('separate',15,dest('body',620,210)),
    stacked('stack-explicit',15,stack('q',[member('body'),answer],378),explicit),
    stacked('other-name',18,stack('q',[member('transfer'),answer],414)),
    stacked('reserved',23,stack('q',[member('body'),{...answer,minHeight:px(126)}],390)),
    direct('into-stack',17,stack('q',[member('body'),answer],438)),
    chained('from-link',[frame(),other]),chained('last-name',[other,frame('mid')]),
    chained('prefer-flow',[frame('mid'),{...other,flow:true}]),
    direct('to-link',16,sheet('q',[frame('body',620,126,77,122,{next:'mid'}),frame('mid',620,168,86,360)])),
  ];
}
export function run(p,src,assets){
  capture(p,assets,cases(),['explicit-14','narrow','answer-long']);
}
