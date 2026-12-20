// Compare the occupied rectangle of a tab with the source it paints.
// The same frame also has to leave a usable measure for the story.
import {capture} from './spacing.mjs';

const px=value=>({value,unit:'px'});
const ink=hex=>({hex,model:'hex'});
const pos=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const passage='Water moves between green stones and trees. Across the river lies the village.';
const lake='湖から流れ出た小川は、村を横切り、やがて川にそそぎます。山には雪が残っています。';
const labels={position:'top-left',height:px(40),paddingX:px(14),offset:px(32),inset:px(11),
  fontFamily:'EB Garamond',fontWeight:400,fontSize:px(24),background:ink('#a07530')};
const headings={fontFamily:'EB Garamond',fontSize:px(27),fontWeight:400,lineHeight:px(34),
  indent:px(13),gap:px(12),letterSpacing:px(0),textTransform:'none'};
const base={id:'reed',padding:{left:px(38),right:px(23),top:px(14),bottom:px(21)},background:ink('#a3ced6'),
  body:{fontSize:px(30),lineHeight:px(42),fontFamily:'EB Garamond',firstLineIndent:px(0),textAlign:'left',
    hyphenation:{enabled:false}}};
export function box(key,mode,options={}) {
  const {tab='Lake',text=passage,title='',label={},heading={},frame={},stripe,stack=false,local,rtl=false,
    inline=false,locale='en',pad={},size=536}=options;
  const config={locale,direction:rtl?'rtl':'ltr',layout:{layoutType:'single',writingMode:mode},
    page:{width:px(1760),height:px(1960)},bodyText:{...base.body,snapToGrid:false},
    header:{elements:[]},footer:{elements:[]}};
  const inherited={...base,padding:{...base.padding,...pad},label:{...labels,...label},titleStyle:{...headings,...heading}};
  if(stripe)inherited.stripe={enabled:true,side:stripe,width:px(8),color:ink('#378956')};
  config.calloutStyles=[inherited,{id:'bank',extends:'reed'},{id:'pond',extends:'bank'}];
  const body={name:'body',style:'pond',width:px(size),placement:pos(93,156),...frame};
  if(local)Object.assign(body,{writingMode:local,height:px(480)});
  const template={id:'p',area:'trim',frames:[body]};
  if(stack){
    delete body.placement;
    template.groups=[{name:'cards',kind:'grid',columns:1,rowAlign:'start',repeat:{frames:['body']},rowGap:px(16),
      placement:{...pos(93,156),size:{width:px(size),height:px(1300)}}}];
  }
  config.pageTemplates=[template];
  const story=(name,value)=>':::frame{slot=body'+(name?' label="'+name+'"':'')+(title?' title="'+title+'"':'')+'}\n'+value+'\n:::';
  let source=story(tab,text);
  if(stack)source+='\n\n'+story('River','The reeds.')+'\n\n'+story('Sea',text);
  if(inline)source=story(tab,'- Green stone\n- Willow\n- Alder');
  return {key,config,resources:[],markdown:'::::page{template=p}\n'+source+'\n::::'};
}

export function cases(){
  const examples=[];
  for(const [prefix,mode,rtl]of [['h','horizontal-tb',false],['v','vertical-rl',false],['r','horizontal-tb',true]]){
    const add=(name,opts)=>examples.push(box(prefix+'-'+name,mode,{...opts,rtl}));
    const title='Reeds at sunset';
    add('plain',{tab:''});add('label');add('title',{tab:'',title});add('both',{title});
    add('joined',{title,label:{joined:true,offset:px(2)}});
    add('foot',{title,label:{position:'bottom-left'}});
    add('foot-joined',{title,label:{joined:true,position:'bottom-right'}});
    add('negative',{title,label:{position:'top-right',offset:px(-6)}});
    add('flat',{label:{offset:px(0),inset:px(0)}});
    add('em',{title,label:{height:{value:1.75,unit:'em'},offset:{value:0.6,unit:'em'}}});
    add('extra',{title,frame:{padding:{right:px(101),top:px(44)}}});
    add('long',{title:'Small streams flowing from beneath a glacier to water the olive groves',size:370});
    add('title-gap',{title,heading:{gap:px(0),indent:px(0)}});
    add('rotated',{title,frame:{rotate:17}});
    add('list',{inline:true});
    add('stack',{title,stack:true});
    add('fit',{title,frame:{height:px(153),fit:{minScale:0.65}}});
    add('local',{title,local:mode==='vertical-rl'?'horizontal-tb':'vertical-rl'});
    for(const side of ['start','end','left','right','top'])add('stripe-'+side,{title,stripe:side});
    for(const position of ['top-start','top-end','bottom-start','bottom-end'])add(position,{label:{position}});
    for(const direction of ['ltr','rtl'])for(const side of ['start','end']){
      add(direction+'-'+side,{title,frame:{direction},label:{position:'top-'+side},stripe:side});
    }
    add('lake',{tab:'湖の水',text:lake,locale:'ja'});
    add('river',{tab:'小川',text:lake,title:'川と村',locale:'ja'});
  }
  return examples;
}

export function attach(layout,doc){
  const blocks=new Map(doc.blocks.map(b=>[b.id,b]));
  for(const page of layout.pages)for(const frame of page.frames) {
    const card=blocks.get(frame.id);
    if(!card?.callout)throw Error(frame.id);
    const overlay=card.designOverlay?.blocks??[];
    const get=kind=>overlay.filter(b=>b.kind==='text'&&b.attr===kind);
    const lines=kind=>get(kind).flatMap(b=>b.lines.map(l=>[l.text,b.bbox.x+l.xOffset,l.width,l.baselineY]));
    frame.furniture={tab:get('label')[0]?.bbox??null,label:lines('label'),title:lines('title')};
  }
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['h-both','v-both','v-stack'],attach);
}
