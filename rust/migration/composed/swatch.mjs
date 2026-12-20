// Inline objects in named frames. The IDs match authored palette keys.
import { capture } from './spacing.mjs';

const px = value => ({value,unit:'px'});
const entry = (id,hex) => ({id,name:id,value:{model:'hex',hex}});
function frame(key,source,width=1380,style={}) {
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+source+'\n:::\n::::',resources:[],
    config:{pageTemplates:[{id:'p',frames:[{name:'body',width:px(width),height:px(2020)}]}],
      colorPalette:[entry('sea','#1582c5'),entry('ink','#092132')],
      layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},
      bodyText:{hyphenation:{enabled:false},fontFamily:'EB Garamond',fontSize:px(38),lineHeight:px(52),
        textAlign:'left',firstLineIndent:px(0),...style}}};
}
function cases() {
  const cue=':swatch{color="sea" size=9pt border=none}';
  const rounded=':swatch{color=#c13a size=1.5em border="2px ink" radius=3px gap=4px}';
  const words='The chart shows '+cue+' rivers, '+rounded+' roads and '+cue+' the lakes near the city.';
  return [
    frame('ordinary','A B'),
    frame('only',cue),
    frame('palette','A '+cue+' B'),
    frame('attached','c'+cue+'onsectetur'),
    frame('linked','[c](#page-1)'+cue+'[onsectetur](#page-1)'),
    frame('middle','a'+rounded+'b'),
    frame('edge',cue+'Blue'+rounded),
    frame('neighbours',cue+rounded+cue),
    frame('repeat','One '+cue+' two '+cue+' three '+cue+'.'),
    frame('round',rounded+' Red'),
    frame('alpha',':swatch{color=#Ff33aa77} pink'),
    frame('short',':swatch{color=#7a3} grass'),
    frame('rgba',':swatch{color="rgba(200, 21, 33, 0.4)"} earth'),
    frame('unknown',':swatch{color=missing} blank'),
    frame('empty',':swatch{color=""} text'),
    frame('missing',':swatch{size=10px} text'),
    frame('invalid',':swatch{color=sea gap=-8px size=0px border=-2px} Sea'),
    frame('tiny',':swatch{color=ink size=0.1px} Ink'),
    frame('tall','a :swatch{color=sea size=87px} b'),
    frame('hard','A '+cue+'  \n'+rounded+' B'),
    frame('marks','A **'+cue+' in** *'+cue+' italic*.'),
    frame('accents','🔍 '+cue+' béluga '+rounded+' ô.'),
    frame('heading','# '+cue+' Azure'),
    frame('rtl','سلام '+rounded+' عالم'),
    frame('cjk','縦書き'+cue+'世界。'),
    frame('mixed','A '+cue+' 世界。'),
    frame('wrap',words,306),
    frame('wrap-narrow',words,134),
    frame('justify',words,317,{textAlign:'justify'}),
    frame('overfull',':swatch{color=ink size=70px} a',55),
  ];
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['attached','round','wrap']);
}
