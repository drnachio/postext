// Read the actual design text after numbering, including the link it
// names. The carrier's source content is compared independently.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const at=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const words=(n,s='River')=>Array.from({length:n},(_,i)=>s+' '+(i+1)).join('  \n');
const story=(slot,value)=>':::frame{slot='+slot+'}\n'+value+'\n:::';
const sheet=(template,content='',attrs='')=>'::::page{template='+template+attrs+'}\n'+content+'\n::::';
const join=(...parts)=>parts.filter(Boolean).join('\n\n');
const next='See page {page}';
const last='From page {page}';
const go=(continueIn,mark=next,fromMark=last)=>({overflow:{continueIn,mark,fromMark}});
const frame=(name,x=108,options={})=>({
  name,width:px(508),height:px(252),placement:at(x,133),...options,
});
const page=(id,frames,extra={})=>({id,area:'trim',frames,...extra});
const line=n=>story('body',words(n));
const empty=page('other',[frame('aside')]);
const aside=sheet('other',story('aside','Between.'));
function input(key,markdown,templates,pageNumbering={},config={}){
  return {key,markdown,resources:[],config:{
    page:{width:px(1000),height:px(1400),pageNumbering},layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},
    bodyText:{fontFamily:'EB Garamond',fontSize:px(32),lineHeight:px(42),
      firstLineIndent:px(0),textAlign:'left',hyphenation:{enabled:false}},
    pageTemplates:templates,...config,
  }};
}
function single(key,n=15,{numbering,prefix,send,receive,x=108,sourcePair=false,targetPair=false,
  config,attrs='',origin={},destination={},via='template:q'}={}){
  const first=page('p',[frame('body',x,{...go(via),...send})],{spread:sourcePair,...origin});
  const after=page('q',[frame('article',targetPair?1260:140,{flow:true,...go('template:q'),...receive})],
    {spread:targetPair,...destination});
  return input(key,join(prefix,sheet('p',line(n),attrs+(sourcePair?' spread':''))),[first,after],numbering,config);
}
function jump(key,gap,options={}){
  const {start='',end='',numbering,receive={}}=options;
  return input(key,join(sheet('p',line(9),' id=start'+start),gap,sheet('q','',' id=finish'+end)),[
    page('p',[frame('body',108,go('page:finish#notes'))]),
    page('q',[frame('notes',108,{height:px(738),...receive})]),empty,
  ],numbering);
}
export function cases(){
  const roman={format:'lower-roman',startAt:5};
  const sourcePair={sourcePair:true};
  const targetPair={targetPair:true};
  const repeat=go('next-page');
  const label={attrs:' label="Front"'};
  const answer=go('template:q',false,'Return to {page}');
  const both=go('template:q','From here to {page} and {page}','Previous {page} or {page}');
  return [
    ...[1,6,7,9,13,20,28].map(n=>single('lines-'+n,n)),
    ...[0,1,7,79,99,999].map(startAt=>single('offset-'+startAt,18,{numbering:{startAt}})),
    ...['upper-roman','lower-roman','upper-alpha','lower-alpha'].map(format=>
      single(format,15,{numbering:{format,startAt:19}})),
    single('prefix',19,{prefix:'An ordinary preface.'}),
    single('restart',12,{prefix:':::numbering{format=lower-roman startAt=8}'}),
    single('custom',11,label),
    single('quiet',11,{attrs:' label=""'}),
    single('repeat',22,{via:'next-page',numbering:roman}),
    single('default',16,{via:'next-page',origin:{overflowTemplate:'q'},numbering:roman}),
    single('received',12,{receive:answer,numbering:roman}),
    single('suppressed',19,{send:go('template:q',false),receive:go('next-page',false)}),
    single('static',18,{send:go('template:q','Next','Earlier'),receive:go('next-page','Next','Earlier')}),
    single('twice',16,{send:both,receive:both,numbering:roman}),
    single('left',12,sourcePair),single('right',12,{...sourcePair,x:1340}),
    single('edge',12,{...sourcePair,x:727,send:{crossGutter:true}}),
    single('left-numbered',13,{...sourcePair,numbering:roman}),
    single('right-label',19,{...sourcePair,x:1390,attrs:' label="xiv"'}),
    single('receive-spread',18,targetPair),
    single('spread-after-blank',18,{...targetPair,prefix:'Before.'}),
    single('aligned',22,{...sourcePair,...targetPair,numbering:roman}),
    single('repeated-pair',22,{...sourcePair,send:repeat,numbering:roman}),
    single('numbered-pair',13,{...sourcePair,x:1355,numbering:{startAt:97}}),
    single('narrow',18,{send:{width:px(219)},receive:{width:px(219)},numbering:roman}),
    single('wrapping',21,{send:{width:px(174)},receive:{width:px(174)},numbering:{startAt:98}}),
    single('long',78,{numbering:{format:'lower-roman',startAt:8}}),
    ...['left','center','right'].map(align=>{
      const kind={style:'note'};
      const config={calloutStyles:[{id:'note',name:'Notice',continuesMarkerAlign:align,
        continuesMarkerItalic:false,padding:{top:px(0),bottom:px(0),left:px(0),right:px(0)}}]};
      return single('align-'+align,14,{send:kind,receive:kind,config,numbering:roman});
    }),
    ...[118,130,148,165].map(w=>single('rewrap-'+w,13,{
      send:{width:px(w)},receive:{width:px(w)},numbering:{startAt:188}})),
    single('padded',12,{send:go('template:q','  See {page}  ','  From {page}  '),numbering:roman}),
    single('zero-prefix',14,{numbering:{startAt:8,format:'decimal-02'}}),
    single('empty-label-only',15,{send:go('template:q','{page}','{page}'),attrs:' label=""'}),
    single('left-repeated',24,{...sourcePair,...targetPair,x:180,numbering:{startAt:64}}),
    single('jump-back-prefix',15,{prefix:join('Opening.',':::pagebreak','More.',':::pagebreak',
      'A third page.',':::numbering{startAt=36 format=lower-roman}')}),
    input('queued',sheet('p',join(line(9),story('front',words(8,'Rock')))),[
      page('p',[frame('body',70,{width:px(380),...go('template:q')}),
        frame('front',535,{width:px(380),...go('template:q')})]),
      page('q',[frame('notes',108,{height:px(504)})]),
    ],roman),
    jump('jump',''),jump('later',aside),jump('further',join(aside,aside,aside)),
    jump('named',aside,{start:' label="Front"',end:' label="Finish"'}),
    jump('silent',aside,{start:' label=""',end:' label=""'}),
    jump('roman',aside,{numbering:roman}),
    jump('change',join(aside,':::numbering{format=upper-roman startAt=54}')),
    jump('override',aside,{receive:{overflow:{fromMark:'Return {page}'}}}),
  ];
}

function project(layout,doc){
  doc.pages.forEach((page,i)=>{
    page.composed?.frames.forEach((frame,k)=>{
      const marks=[];
      for(const id of frame.blockIds){
        const box=page.floats?.find(b=>b.id===id);
        for(const b of box?.designOverlay?.blocks??[]){
          if(b.kind!=='text'||!b.artifact)continue;
          const h=b.bbox.height/b.lines.length;
          for(const [j,l] of b.lines.entries()){
            marks.push([l.text,b.bbox.x+l.xOffset,b.bbox.y+j*h,l.width,l.baselineY]);
          }
        }
      }
      layout.pages[i].frames[k].marks=marks;
    });
  });
}
export function run(p,src,assets){
  capture(p,assets,cases(),['left-numbered','long','named'],project);
}
