// Distinguish the paragraph route from the orientation of a single run.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const passage='Going back through the small towns of the valley, the road passes the old school and crosses the river near the market.';
const tail='Summer by the river.';
const withText=word=>passage+' '+word+' '+tail;
const controls=[
  ['words',withText(passage)],['accent',withText('Café de León, petit déjeuner. Un été à Genève.')],
  ['decomposed',withText('Cafe\u0301, sen\u0303al, Franc\u0327ois.')],
  ['greek',withText('Αθήνα και Θεσσαλονίκη')],['cyrillic',withText('Москва и Санкт-Петербург')],
  ['formatted',withText('A *river* on the **map** and a [path through the fields](#path).')],
  ['identifier',withText('A03 B7 12d F4c')],['year',withText('The year 2025 and the year 2001.')],
  ['grouped',withText('The figure 1,000.50 was recorded.')],['date',withText('Jan 12, 2025.')],
  ['digits',withText('12')],['no-combine',withText('12'),{uprightDigits:0}],
  ['year-cell',withText('2025'),{uprightDigits:4}],
  ['marks',withText('!?')],['paired',withText('!?'),{region:'japan'}],
  ['three',withText('!!?'),{region:'japan'}],['attached',withText('What!?'),{region:'japan'}],
  ['em',withText('apple — tree')],['upright',withText('× ℃ ©')],['han',withText('人と川')],
  ['han-digits',withText('第12回')],['astral',withText('🌲')],
  ['hard',passage+'  \n'+tail],['direction',withText(passage),{},true],
];
function sample([id,text,cjk={},rtl=false],mode,style) {
  const horizontal=mode==='horizontal';
  const writingMode=horizontal?'horizontal-tb':'vertical-rl';
  const width=mode==='narrow'?241:510;
  return {key:mode+'-'+style+'-'+id,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+text+'\n:::\n::::',
    resources:[],config:{page:{width:px(1820),height:px(1820)},layout:{layoutType:'single',writingMode},
      ...(rtl?{direction:'rtl'}:{}),header:{elements:[]},footer:{elements:[]},cjk,
      bodyText:{fontFamily:'EB Garamond',fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0),
        textAlign:style==='justify'?'justify':'left',optimalLineBreaking:style!=='greedy',
        hyphenation:{enabled:false},snapToGrid:false},
      pageTemplates:[{id:'p',area:'trim',frames:[{name:'body',width:px(width),height:px(1500)}]}]}};
}
export function cases(){
  return [['horizontal','optimal'],['vertical','optimal'],['narrow','optimal'],['vertical','justify'],['narrow','greedy']]
    .flatMap(([mode,style])=>controls.map(row=>sample(row,mode,style)));
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['vertical-optimal-words','narrow-optimal-accent','vertical-justify-year']);
}
