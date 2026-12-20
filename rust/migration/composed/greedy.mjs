// The text of a greedy line can include a space beyond its ink
// and manuscript range. Record original code points without trimming.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const sentence='Blackbirds sing at dawn under the apple trees. Their calls wake the town.';
const s=Array(3).fill(sentence).join(' ');
function card(key,text=s,style={},frame={}){
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+text+'\n:::\n::::',
    resources:[],config:{page:{width:px(1300),height:px(2120)},layout:{layoutType:'single'},
      header:{elements:[]},footer:{elements:[]},bodyText:{fontFamily:'EB Garamond',
      fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',
      optimalLineBreaking:false,hyphenation:{enabled:false},...style},
      pageTemplates:[{id:'p',area:'trim',frames:[{name:'body',width:px(370),height:px(1800),...frame}]}]}};
}
function cases(){
  return [
    card('plain'),card('ragged',s,{optimalLineBreaking:true,optimalRagged:false}),
    card('optimal',s,{optimalLineBreaking:true}),card('center',s,{textAlign:'center'}),
    card('justify',s,{textAlign:'justify'}),card('end',s,{textAlign:'right'}),
    card('double',s.replaceAll(' ','  ')),card('three',s.replaceAll(' ','   ')),
    card('tab',s.replaceAll(' apple ','\tapple ')),card('newline',s.replaceAll('. ','.\n')),
    card('forced',s.replaceAll('. ','.  \n')),card('separate',s.replaceAll('. ','.\n\n')),
    card('em',s.replaceAll(' ','\u2003')),card('thin',s.replaceAll(' ','\u2009')),
    card('word-gap',s,{wordSpacing:px(2)}),card('tracking',s,{letterSpacing:px(.48)}),
    card('nbsp',s.replaceAll('at dawn','at\u00a0dawn')),card('bold',s.replaceAll('town','**town**')),
    card('italic','*'+s+'*'),card('link',s.replaceAll('trees','[trees](https://example.org)')),
    card('unicode',s.replaceAll('dawn','🦉')),card('mixed',s.replaceAll('apple','زهرة')),
    card('accent',s.replaceAll('town','café')),card('split',s.replaceAll('town','la\u00adgo')),
    card('discretionary',s.replaceAll('apple','apple\u200b')),
    card('narrow',s,{}, {width:px(175)}),card('large',s,{}, {width:px(625)}),
    card('paragraph',':::paragraphs{style=body}\n'+s+'\n:::'),
    card('numbered','1. '+sentence+'\n2. '+sentence),
    card('quoted','> '+sentence),card('anchor',s.replaceAll('wake','[wake]{#action}')),
  ];
}
export function run(p,src,assets){ capture(p,assets,cases(),['plain','double','bold']); }
