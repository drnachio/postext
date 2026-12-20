// Answers attached to a story must follow its final part. A second
// occupied or pinned member ends the run of attached empty slots.
import { capture } from './spacing.mjs';
import { control } from './stacks.mjs';

const px=value=>({value,unit:'px'});
const fixed=(n,h,style={})=>({n,style:{height:px(h),...style}});
const send=(n,style={},mark=false)=>({n,style:{overflow:{continueIn:'next-page',mark},...style}});
const empty=fixed(0,126);
const intro=fixed(1,169);
const last=fixed(1,180,{minHeight:px(104)});
const answer=(n,extra={},height=290)=>control('answer-'+n,height,[send(n,extra),empty]);
const here=(n,extra={},height=328)=>control('next-'+n,height,[intro,send(n,extra)]);
const centered=(n,extra={},height=352)=>control('middle-'+n,height,[intro,send(n,extra),last]);
function cases(){
  const short=fixed(0,65);
  const stayed=fixed(1,95);
  const pin=fixed(0,53,{pin:true});
  const withMark=send(18,{},'Continued');
  const fixedStart={width:px(509),placement:{anchor:{to:'container',edge:'top-left'},offset:{x:px(85),y:px(131)}}};
  const elastic=control('elastic',350,[fixed(1,108,fixedStart),send(50)]);
  delete elastic.config.pageTemplates[0].groups[0].placement;
  const keep=control('keep-all',319,[intro,send(11)]);
  keep.config.pageTemplates[0].overflowTemplate='p';
  return [
    ...[1,3,4,5,6,7,9,10,12,16,19,32].map(n=>answer(n)),
    ...[2,3,4,5,6,9,13,22,32].map(n=>here(n)),
    ...[1,2,4,5,8,12,14,18,27].map(n=>centered(n)),
    control('multi',316,[send(17),short,short]),
    control('spacer',350,[send(15),short,stayed]),
    control('pin',379,[send(15),pin,short]),
    control('first',354,[send(16),stayed]),
    control('tail',387,[intro,send(13),short]),
    control('two',373,[send(19),send(17)]),
    control('three',472,[intro,send(14),send(5)]),
    control('short-fixed',327,[intro,send(12,{height:px(131)})]),
    control('capped',335,[intro,send(16,{maxHeight:px(170)})]),
    control('filled',327,[intro,send(9,{height:'fill'})]),
    control('marks',337,[intro,withMark]),
    control('marks-answer',359,[withMark,short]),
    control('both-marks',322,[intro,send(22,{overflow:{continueIn:'next-page',mark:'More',fromMark:'Previous'}})]),
    control('after-shrink',332,[intro,send(8,{fit:{preferContinue:false}})]),
    control('center',395,[intro,send(16)],{align:'center'}),
    control('end',395,[intro,send(16)],{align:'end'}),
    elastic,keep,
  ];
}
export function run(p,src,assets){
  capture(p,assets,cases(),['answer-32','next-22','middle-18']);
}
