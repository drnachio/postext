// Same typography on both sides of the sheet. Use asymmetric margins,
// padding and intrinsic resolution to expose an exchanged axis.
import { run as capture } from './figures.mjs';

const px = value => ({value,unit:'px'});
const asset = {id:'map',kind:'bitmap',typeId:'picture',altText:'A bridge.',
  bitmap:{fileId:'bridge.png',format:'png',width:180,height:90,resolution:300},placement:{position:'here'}};
const marks = ':::figure{resource="map" slot="picture"}\n:::\n';
const pad = {top:px(7),bottom:px(11),left:px(13),right:px(17)};
const across = 'vertical-rl';
const flat = 'horizontal-tb';

function control(key,mode=flat,extra={},settings={}) {
  const {caption=false, direction='ltr', binding, double=false, repeat=false,
    mirror=true, words=false, pos=false, tight=false} = settings;
  const frame={name:'picture',width:px(tight?151:360),height:px(280),...extra};
  if (pos) frame.placement={anchor:{to:'container',edge:'top-left'},offset:{x:px(60),y:px(46)}};
  const frames=[frame];
  if(words)frames.push({name:'title',width:px(382),height:px(160),placement:{
    anchor:{to:'#picture',edge:'below'},offset:{x:px(0),y:px(24)}}});
  const sheet='::::page{template=p}\n'+marks+(words?':::frame{slot=title}\nTwo rivers meet.\n:::\n':'')+'::::';
  const picture={...asset,...caption?{caption:'A bridge.'}:{}};
  return {key,markdown:repeat?sheet+'\n\n'+sheet:sheet,resources:[picture],
    config:{pageTemplates:[{id:'p',frames,...double?{spread:true}:{}}],
      page:{width:px(1000),height:px(1400),margins:{top:px(54),bottom:px(76),left:px(90),right:px(40),mirror},
        ...binding?{binding}:{}},
      layout:{layoutType:'single',writingMode:mode},header:{elements:[]},footer:{elements:[]},
      resourceTypes:[{id:'picture',name:'Picture',shortLabel:'',numberingTemplate:'',resetOn:'never',counterFormat:'decimal',captionPrefix:''}],
      direction,bodyText:{hyphenation:{enabled:false},fontFamily:'EB Garamond',fontSize:px(32),lineHeight:px(42)}}};
}

export function run(p,src,assets) {
  const inputs=[];
  for(const [name,mode,dir] of [['ltr',flat,'ltr'],['mirror',flat,'rtl'],['vertical',across,'ltr']]) {
    const add=(suffix,frame={},settings={})=>inputs.push(control(name+'-'+suffix,mode,frame,{direction:dir,...settings}));
    add('plain');
    add('caption',{padding:pad},{caption:true});
    add('auto',{height:'auto',padding:pad},{caption:true});
    add('offset',{padding:pad},{pos:true,tight:true});
    add('turned',{writingMode:mode===flat?across:flat,padding:pad},{caption:true});
    add('text',{}, {words:true});
    add('repeat',{}, {repeat:true});
    add('left',{}, {binding:'left',repeat:true});
    add('right',{}, {binding:'right',repeat:true});
    add('unmirrored',{}, {mirror:false,repeat:true});
    add('spread',{}, {double:true});
  }
  capture(p,src,assets,inputs);
}
