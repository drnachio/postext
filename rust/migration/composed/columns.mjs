// Distinguish frame measurement, legal column breaks, fit trials and
// continuation. Host captures are immutable and always use real fonts.
import { capture } from './spacing.mjs';

const px = value => ({value,unit:'px'});
const names = ['Ash','Birch','Cedar','Dogwood','Elm','Fir','Ginkgo','Hazel','Ivy','Juniper','Kiwi','Linden','Maple','Nut','Oak','Pine','Quince','Rose','Sage','Teak','Ulex','Vine','Willow','Yew'];
const rows = (n,from=0) => names.slice(from,n+from).join('  \n');
const paras = (n,from=0) => names.slice(from,n+from).join('\n\n');
const water = 'Rain runs down the mountain. A stream picks up the pebbles, turning them over. Round the next bend the water runs clear.';
const heading = '## Plants';
const passage = rows(5)+'\n\n'+heading+'\n\n'+rows(6,5);
const chain = (name,columns,extra={}) => ({
  name,columns,columnGap:px(32),width:px(900),...extra,
});
function item(key,body,options={}) {
  const {columns=2,frame={},settings={},bodyText={},headingStyle={},next}=options;
  const frames=[chain('body',columns,frame)];
  if (next) frames.push(next);
  const config={pageTemplates:[{id:'p',frames}],layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},
    bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false},fontSize:px(32),
      lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',...bodyText},
    headings:{keepWithNext:true,...headingStyle},...settings};
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+body+'\n:::\n::::',resources:[],config};
}
function cases() {
  const tight={height:px(162)};
  const overflow={continueIn:'next-page'};
  const padded={top:px(15),left:px(13),right:px(17),bottom:px(21)};
  return [
    item('single',rows(7),{columns:1}),
    item('even-lines',rows(8)),item('odd-lines',rows(9)),
    item('odd-paragraphs',paras(7)), item('mixed',rows(4)+'\n\n'+rows(5,5)),
    item('one-word','Elder'),item('two-rows',rows(2)),item('three-rows',rows(3)),
    item('one-left',rows(3),{bodyText:{avoidOrphans:false}}),
    item('one-right',rows(3),{bodyText:{avoidWidows:false}}),
    item('thin-last',rows(7),{bodyText:{orphanMinLines:4,widowMinLines:2}}),
    item('thin-first',rows(7),{bodyText:{orphanMinLines:2,widowMinLines:5}}),
    item('keep-heading',passage),
    item('free-heading',passage,{headingStyle:{keepWithNext:false}}),
    ...[true,false].map(keepWithNext=>item('lead-'+keepWithNext,rows(2)+'\n\n'+heading+'\n\n'+rows(5,2),{headingStyle:{keepWithNext}})),
    item('pair',heading+'\n\n'+rows(2)),
    item('padding',passage,{frame:{padding:padded}}),
    item('auto-fit',passage,{frame:{fit:{minScale:.9}}}),
    item('fixed-tall',passage,{frame:{height:px(1020)}}),
    item('fixed-short',passage,{frame:tight}),
    item('tight-fit',passage,{frame:{height:px(285),fit:{minScale:.85}}}),
    item('three-columns',rows(17),{columns:3}),
    item('four-columns',paras(11),{columns:4}),
    item('six-columns',rows(22),{columns:6}),
    item('cap-columns',rows(21),{columns:8}),
    item('prose',water+'\n\n'+water),item('prose-heading',water+'\n\n'+heading+'\n\n'+water),
    item('prose-list',water+'\n\n- Maple\n- Fir\n- Oak'),
    item('padded-middle',rows(9),{frame:{padding:padded,height:px(440),verticalAlign:'middle'}}),
    item('rtl-columns',paras(6),{settings:{direction:'rtl'}}),
    item('next-page',rows(16),{frame:{...tight,overflow}}),
    item('next-unmarked',rows(16),{frame:{...tight,overflow:{...overflow,mark:false}}}),
    item('next-small',rows(5),{frame:{height:px(108),overflow:{...overflow,mark:false}}}),
    item('next-paragraphs',paras(14),{frame:{...tight,overflow:{...overflow,mark:false}}}),
    item('next-with-heading',passage,{frame:{height:px(220),overflow}}),
    item('thread',paras(8),{frame:{height:px(185),next:'tail'},next:chain('tail',3,{height:px(320)})}),
  ];
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['odd-lines','keep-heading','prose-heading']);
}
