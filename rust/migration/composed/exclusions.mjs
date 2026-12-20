// An exclusion changes a line's available span before a legal cut.
// Keep the original text at every position, including the narrow tails.
import {capture} from './spacing.mjs';

const px=value=>({value,unit:'px'});
const text='In the middle course, farmers open small canals so the river water runs between the rows. Without it, tomatoes and lettuces would not grow in summer. A single canal can carry water for many kilometres.';
const second='A river changes its course between seasons. At the bend, a footpath leads across the fields and up to a row of houses.';
const rich='Going through the *small towns* of the **valley**, the road passes the old school and crosses the river near the market.';
const numbered=Array.from({length:5},(_,i)=>(i+1)+'. Road to the market and the river behind the fields.').join('\n');
const pos=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const front=(x=0,y=0,w=134,h=161,extra={})=>({name:'mask',width:px(w),height:px(h),exclude:'push',layer:2,
  placement:pos(72+x,80+y),...extra});
const left=front();
const right=front(366);
const middle=front(183);
const corner=front(0,0,134,161,{placement:{anchor:{to:'#body',edge:'top-right'}}});
const repeated=[left,front(374,112,126,126,{name:'second'}),front(0,203,104,126,{name:'third'})];
const normals={fontFamily:'EB Garamond',fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',
  snapToGrid:false,hyphenation:{enabled:false}};
function box(key,push=left,opts={}){
  const {gap=0,source=text,body={},frame={},layout={},extra={},page={},height=1430,tail=[],before=false,
    resources=[],add='',style}=opts;
  const f={name:'body',width:px(500),placement:pos(72,80),...(height===null?{}:{height:px(height)}),...frame};
  const masks=Array.isArray(push)?push:[push];
  const frames=before?[...masks,f,...tail]:[f,...tail,...masks];
  const wrap=gap===null?{}:{wrap:{gap:px(gap)}};
  return {key,config:{page:{width:px(1830),height:px(1820),...page},layout:{layoutType:'single',...wrap,...layout},
    header:{elements:[]},footer:{elements:[]},bodyText:{...normals,...body},locale:'en',
    pageTemplates:[{id:'p',area:'trim',frames,...style}],...extra},
    markdown:'::::page{template=p}\n:::frame{slot=body}\n'+source+'\n:::'+add+'\n::::',resources};
}
const triangle=[{x:1,y:0},{x:1,y:1},{x:0,y:1}];
const diamond=[{x:.5,y:0},{x:1,y:.5},{x:.5,y:1},{x:0,y:.5}];
function picture(key,x,points,opts={}) {
  const {margin,wrap='contour',w=194,h,frameExtra={},...config}=opts;
  const push=front(x,0,w,h,{wrap,...frameExtra});
  if(h===undefined)delete push.height;
  const contour=points?{points,...(margin==null?{}:{margin:px(margin)})}:undefined;
  const fig={id:'pic',typeId:'figure',kind:'svg',caption:'',createdAt:0,updatedAt:0,
    svg:{fileId:'image.svg',width:400,height:400},placement:{position:'here'},contour};
  return box(key,push,{...config,resources:[fig],add:'\n\n::resource{id="pic" slot="mask"}'});
}

function repeatedBoxes(key,gap,options={}){
  const {automatic=false,columns=1,padding=146}=options;
  const mask=front(0,0,124,145,{placement:{anchor:{to:'#body',edge:'top-right'},offset:{x:px(-10),y:px(10)}}});
  const item=t=>':::frame{slot=body}\n'+t+'\n\n:::frame{slot=mask}\nMap.\n:::\n:::';
  const data=box(key,mask,{gap});
  data.markdown='::::page{template=p}\n'+[text,rich,second].map(item).join('\n\n')+'\n::::';
  const frame={name:'body',width:px(564),padding:{right:px(padding)},...automatic?{}:{minHeight:px(430)}};
  const width=columns*564+(columns-1)*60;
  const group={kind:'grid',name:'cards',columns,rowAlign:'start',repeat:{frames:['body','mask']},
    placement:{...pos(72,80),size:{width:px(width),height:px(1560)}},columnGap:px(60),rowGap:px(50)};
  data.config.pageTemplates[0]={id:'p',area:'trim',frames:[frame,mask],groups:[group]};
  return data;
}

export function cases(){
  const examples=[
    repeatedBoxes('grid-pad',null),repeatedBoxes('grid-gap',16),repeatedBoxes('grid-auto',17,{automatic:true}),
    repeatedBoxes('grid-full',16,{padding:0}),repeatedBoxes('grid-two',17,{columns:2,padding:0}),
    box('control',[]),box('no-push',{...left,exclude:'none'}),
    box('left'),box('right',right),box('middle',middle),box('second-half',front(196)),
    box('masks',repeated),box('neighbours',[front(0,0,111),front(422,0,78,221,{name:'mask2'})]),
    box('before',right,{before:true}),box('default-gap',left,{gap:null}),box('zero-gap',left),
    box('gap',right,{gap:35}),box('wide',front(60,0,420,72)),box('full',front(0,0,500,83)),
    box('outside',front(510,42)),box('gap-only',front(509,42),{gap:37}),
    box('above',front(0,-60,120,59)),box('below',front(0,910,120,59)),
    box('last-slot',front(355,310,145,124)),box('rotated',{...right,rotate:-23}),
    box('turned-text',left,{frame:{rotate:19}}),box('offset-turn',{...right,rotate:90}),
    box('rtl',right,{frame:{direction:'rtl'}}),box('mirrored',left,{extra:{direction:'rtl'}}),
    box('mirrored-right',right,{extra:{direction:'rtl'}}),
    box('own-mode',right,{frame:{writingMode:'vertical-rl'}}),
    box('vertical-rl',left,{layout:{writingMode:'vertical-rl'}}),
    box('vertical-lr',right,{layout:{writingMode:'vertical-lr'}}),
    box('anchor',corner),box('auto',left,{height:null}),box('auto-anchor',corner,{height:null,gap:12}),
    box('first-indent',left,{body:{firstLineIndent:px(45)}}),
    box('second-indent',right,{body:{firstLineIndent:px(33),hangingIndent:true}}),
    box('rich',right,{source:rich+'\n\n'+text}),
    box('numbered',left,{source:numbered}),box('spaced',repeated,{source:rich+'\n\n'+second,body:{paragraphSpacing:px(17)}}),
    box('edge-padding',right,{frame:{padding:{top:px(15),left:px(18),right:px(67)}}}),
    box('styled',right,{frame:{style:'box'},extra:{calloutStyles:[{id:'box',
      padding:{left:px(42),right:px(10),top:px(33),bottom:px(21)},body:{fontSize:px(28),lineHeight:px(38)}}]}}),
    box('hard-breaks',right,{source:rich+'  \n'+second}),
    box('label',right,{source:'## The road\n\n'+second}),
    box('shifted',left,{height:670,frame:{verticalAlign:'bottom'}}),
    box('scroll',left,{height:393,frame:{fit:{shrinkText:false}}}),
    box('shrink',right,{height:215}),
    box('thread',corner,{height:168,frame:{next:'tail'},tail:[
      {name:'tail',width:px(500),height:px(1380),placement:pos(705,80)}]}),
    box('narrow-tail',left,{height:168,frame:{next:'tail'},tail:[
      {name:'tail',width:px(370),height:px(1380),placement:pos(705,80)}]}),
    box('right-tail',front(559),{height:168,frame:{next:'tail'},tail:[
      {name:'tail',width:px(500),height:px(1380),placement:pos(626,80)}]}),
    box('repeated',corner,{height:210,frame:{overflow:{continueIn:'next-page',mark:false}},source:text+'\n\n'+second}),
    box('two-cols',left,{frame:{columns:2,columnGap:px(32),width:px(920)}}),
    picture('picture-fallback',306),picture('picture-box',306,triangle,{wrap:'box'}),
    picture('picture-triangle',306,triangle),picture('picture-left',0,diamond),
    picture('picture-margin',306,diamond,{margin:12}),picture('picture-gap',306,triangle,{gap:14}),
    picture('picture-mirrored',306,triangle,{gap:17,extra:{direction:'rtl'}}),
    picture('picture-rotated',306,diamond,{frameExtra:{rotate:30}}),
    picture('picture-short',306,triangle,{h:136,frameExtra:{fit:{imageMinScale:.3}}}),
  ];
  for(const [name,y,h] of [['on',42,42],['in',42.005,41.99],['straddle',41.98,42.04],
    ['out',42.01,42],['touch',84-0.01,42],['early',-36,75]]){
    examples.push(box('bound-'+name,front(0,y,140,h)));
  }
  for(const textAlign of ['left','right','justify','center']){
    for(const optimalLineBreaking of [false,true])examples.push(box(
      [textAlign,optimalLineBreaking?'optimal':'greedy'].join('-'),repeated,{body:{textAlign,optimalLineBreaking}}));
  }
  return examples;
}

export function run(p,src,assets) {
  capture(p,assets,cases(),['control','masks','picture-triangle']);
}
