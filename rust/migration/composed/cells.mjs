// Repeated gallery items and cards. Resolve an internal reference in
// its own column. An external reference belongs to the entire sheet.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const at=(x,y,to='container',edge='top-left')=>({
  anchor:{to,edge},offset:{x:px(x),y:px(y)}
});
const fit=(width=739,height=1030)=>({
  placement:{...at(72,88),size:{width:px(width),height:px(height)}}
});
const slot=(name,text)=>':::frame{slot='+name+'}\n'+text+'\n:::';
const line='The valley follows the river all the way to the sea.';
const link=(to='#photo',edge='below',x=0,y=10)=>({placement:at(x,y,to,edge)});
const title=slot('title','River habitats.');
function document(key,paired,options={}){
  const {main={},caption={},note,group={},order,itemCount=5,module=false,direction,mode='horizontal-tb',
    text=['Ash.',line,'Fir.'],body=['By the shore.'],before=false}=options;
  const frames=[{name:'photo',...main},{name:'caption',...link(),...caption}];
  if(note)frames.push({name:'note',...note});
  const names=order??frames.map(f=>f.name);
  const items=[];
  for(let i=0;i<itemCount;i++) {
    const main=(i+1)+'. '+body[i%body.length];
    const children=[slot('caption',text[i%text.length])];
    if(note)children.push(slot('note','Place '+(i+1)+'.'));
    if(paired)items.push(slot('photo',[main,...children].join('\n\n')));
    else items.push(slot('photo',main),...children);
  }
  const grid={name:'cards',kind:'grid',columns:3,columnGap:px(14),rowGap:px(27),
    repeat:{frames:names},...fit(),...group};
  const page={id:'p',area:'trim',frames:[],groups:[]},pageTemplates=[page];
  if(before)page.frames.push({name:'title',placement:at(43,38),width:px(510)});
  let story=items.join('\n\n');
  if(module){
    const instance=':::module{template="unit"}\n'+story+'\n:::';
    page.groups.push({name:'catalogue',modules:true,kind:'stack',gap:px(13),...fit(900,1250)});
    pageTemplates.push({id:'unit',role:'module',frames,groups:[grid]});
    story=instance+'\n\n'+instance;
  }else{
    page.frames.push(...frames);
    page.groups.push(grid);
  }
  return {key,markdown:'::::page{template=p}\n'+(before?title+'\n\n':'')+story+'\n::::',
    resources:[],config:{pageTemplates,page:{width:px(1200),height:px(1440)},
      header:{elements:[]},footer:{elements:[]},direction,layout:{layoutType:'single',writingMode:mode},
      bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false},fontSize:px(26),
        lineHeight:px(32),firstLineIndent:px(0),textAlign:'left'}}};
}
export function cases(paired=false){
  const sheet=(key,opts)=>document(key,paired,opts);
  const below='#photo';
  const low={...link(below,'below',11,15)};
  const main={height:px(88)},short={text:['Ash.','Birch.','Reeds.']};
  const bottom={...link(below,'bottom',0,14),width:px(110)};
  const high={...link(below,'top-left',-2,-21),width:px(178)};
  const further=link('#caption','below',5,9),auto={width:'auto',...link(below,'bottom',0,7)};
  const defs=[
    sheet('below'),sheet('fixed',{main}),sheet('narrow',{group:fit(509)}),
    sheet('single',{group:{columns:1},itemCount:3}),
    sheet('offset',{caption:low}),sheet('fraction',{caption:{width:{percent:72}}}),
    sheet('declared',{caption:{width:px(177)}}),sheet('maximum',{caption:{maxWidth:px(173)}}),
    sheet('implicit',{group:{placement:undefined},main:{...main,placement:at(102,77)}}),
    sheet('begin',{before:true,group:{placement:undefined},main:{...main,...link('#title','below',0,9)}}),
    sheet('external',{before:true,caption:{...link('#title','below'),width:px(166)}}),
    sheet('free',{caption:{placement:undefined,width:px(150)}}),
    sheet('free-place',{caption:{placement:at(17,11),width:px(153)}}),
    sheet('overshoot',{main,caption:high}),sheet('below-top',{main,caption:high,note:further}),
    sheet('three',{main,caption:low,note:further}),
    sheet('reverse',{main,caption:low,note:further,order:['photo','note','caption']}),
    sheet('side',{main,caption:{...link(below,'right',11,0),width:px(115)}}),
    sheet('fill',{main:{height:'fill'}}),sheet('proportional',{main:{height:{percent:9}}}),
    sheet('min',{main:{minHeight:px(110)}}),sheet('max',{main:{maxHeight:px(50)},body:[line]}),
    sheet('styled',{main,caption:bottom,...short}),sheet('pill',{main,caption:auto,...short}),
    sheet('pill-limit',{main,caption:{...auto,maxWidth:px(160)}}),
    sheet('clip',{group:fit(739,137)}),sheet('clip-top',{group:fit(739,163),caption:high,main}),
    sheet('nested',{module:true,main,group:{rowAlign:'start'}}),
    sheet('nested-three',{module:true,main,caption:low,note:further,group:{columns:2},itemCount:3}),
    sheet('rtl',{direction:'rtl'}),sheet('vertical',{mode:'vertical-rl'}),
    sheet('tall',{main,caption:low,group:{columns:2},itemCount:7}),
  ];
  for(const rowAlign of ['start','center','end','stretch']){
    defs.push(sheet('natural-'+rowAlign,{body:['Clouds.',line],group:{rowAlign}}));
    defs.push(sheet('fixed-'+rowAlign,{main,group:{rowAlign}}));
    defs.push(sheet('cap-'+rowAlign,{main:{maxHeight:px(64)},group:{rowAlign}}));
  }
  return defs;
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['below','three','nested']);
}
