// Case transforms, run size and UTF-16 ownership in named frames.
import { capture } from './spacing.mjs';

const px = value => ({value,unit:'px'});
const named = (v,style='look') => ':::paragraphs{style="'+style+'"}\n'+v+'\n:::';
function frame(key,source,options={}) {
  const {width=1380,style={},bodyText={},settings={}}=options;
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+source+'\n:::\n::::',resources:[],
    config:{pageTemplates:[{id:'p',frames:[{name:'body',width:px(width),height:px(2020)}]}],
      layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},
      paragraphStyles:[{id:'look',name:'Look',fontSize:px(38),lineHeight:px(52),textAlign:'left',
        snapToGrid:false,firstLineIndent:px(0),...style}],
      bodyText:{hyphenation:{enabled:false},fontFamily:'EB Garamond',fontSize:px(38),lineHeight:px(52),
        textAlign:'left',firstLineIndent:px(0),...bodyText},...settings}};
}
function cases() {
  const label=':smallcaps[The Lost River]';
  const accents='Straße, ﬀ and Árbol 🧭 𐐨';
  const greek='άλφα Ἀθήνα ΐ μια';
  const specimen='Text in **bold**, *italic*, '+label+' and ^raised^ with ~sub~.';
  const words='On the northern slope, '+label+' winds between two great boulders. It then crosses the empty plain.';
  const title='Two cities by the sea';
  const upper={textTransform:'uppercase'};
  const small={smallCaps:true};
  return [
    frame('unchanged','Text in ordinary type.'),
    frame('inline',label),
    frame('capitals',':smallcaps[USA 2019]'),
    frame('lower',':smallcaps[aldara]'),
    frame('edges','A:smallcaps[ld]ara and a:smallcaps[b]c.'),
    frame('punctuation','We read '+label+', then '+label+'.'),
    frame('spaced',':smallcaps[Go to Green Hill, 1956.]'),
    frame('hard',label+'  \n'+label),
    frame('marks',specimen),
    frame('italic','*'+label+'*'),
    frame('bold','**'+label+'**'),
    frame('bold-italic','***'+label+'***'),
    frame('accents',':smallcaps['+accents+']'),
    frame('greek',':smallcaps['+greek+']'),
    frame('symbols',':smallcaps[a\u0301, – 23 — Ｅｎｄ]'),
    frame('arabic','Here :smallcaps[سلام Abc] and more.'),
    frame('cjk','縦書き '+label+' 世界。'),
    frame('tracked',label,{bodyText:{letterSpacing:px(2)}}),
    frame('wrap',words,{width:466}),
    frame('wrap-bold',words.replace(label,'**'+label+'**'),{width:391}),
    frame('long-word',':smallcaps[alphabetical]',{width:142}),
    frame('style',named(title),{style:small}),
    frame('style-emph',named(specimen),{style:small}),
    frame('style-upper',named(title),{style:upper}),
    frame('style-accents',named(accents),{style:upper}),
    frame('style-greek',named(greek),{style:upper}),
    frame('style-both',named(title),{style:{...upper,...small}}),
    frame('style-escape',named('A \\*literal\\* and [one](https://postext.dev/).'),{style:small}),
    frame('heading','# '+title,{settings:{headings:{h1:upper}}}),
    frame('heading-mark','# A :smallcaps[small] title'),
  ];
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['inline','marks','wrap']);
}
