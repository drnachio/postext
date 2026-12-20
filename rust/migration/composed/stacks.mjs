// Distinguish height shortage from overflowing text. Every case has a
// declared stack limit, resolved child heights and stable frame names.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const fixed=(height,options={})=>({height:px(height),...options});
const box=(n,style={},name='')=>({n,style,name});
const rows=(tag,n)=>Array.from({length:n},(_,i)=>tag+(i+1)).join('  \n');
export function control(key,height,items,group={}){
  const frames=[],stories=[];
  for(const [i,{style,n,name}] of items.entries()){
    const id=name||String.fromCharCode(97+i);
    frames.push({name:id,...style});
    if(n)stories.push(':::frame{slot='+id+'}\n'+rows(id,n)+'\n:::');
  }
  const stack={name:'stack',kind:'stack',gap:px(12),frames:frames.map(f=>f.name),
    placement:{anchor:{to:'container',edge:'top-left'},offset:{x:px(119),y:px(83)},
      size:{width:px(650),height:px(height)}},...group};
  return {key,markdown:'::::page{template=p}\n'+stories.join('\n\n')+'\n::::',resources:[],config:{
    page:{width:px(1200),height:px(1560)},layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},bodyText:{fontFamily:'EB Garamond',
      fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',hyphenation:{enabled:false}},
    pageTemplates:[{id:'p',area:'trim',groups:[stack],frames}]}};
}

function cases(){
  const blank=box(0,fixed(126));
  const give=box(1,fixed(169));
  const two=box(2);
  const five=box(5);
  const stops=box(4,{minHeight:px(120)});
  const capped=box(1,fixed(180,{minHeight:px(104)}));
  const fit={shrinkText:false};
  const guard=box(2,{fit});
  const move={overflow:{continueIn:'next-page',mark:false}};
  const flex=(n,height,shrink=1,priority=0)=>box(n,fixed(height,{shrink,priority}));
  return [
    control('fits',420,[give,two]),
    control('last-yields',229,[give,two]),
    control('first-yields',229,[two,give]),
    control('empty-first',170,[blank,guard]),
    control('empty-last',170,[guard,blank]),
    control('empty-middle',202,[two,blank,two]),
    control('empty-last-min',180,[guard,box(0,fixed(126,{minHeight:px(80)}))]),
    control('too-small',141,[give,five]),
    control('unfit-body',141,[give,box(5,{fit})]),
    control('minimum',228,[capped,stops]),
    control('minimum-own',191,[stops,box(1,{minHeight:px(80)})]),
    control('minimum-all',116,[capped,stops]),
    control('two-donors',442,[give,five,give]),
    control('two-short',285,[give,stops,capped]),
    control('priority',430,[flex(1,182,1,1),five,flex(1,182,1,3)]),
    control('same-tier',430,[flex(1,182),five,flex(1,182)]),
    control('weights',430,[flex(1,182,2),five,flex(1,182)]),
    control('second-tier',305,[flex(2,182,1,1),five,flex(2,182,1,2)]),
    control('grow',299,[box(4,fixed(92,{maxHeight:px(236)})),two]),
    control('grow-max',260,[box(4,fixed(92,{maxHeight:px(135)})),two]),
    control('grow-fixed',308,[box(4,fixed(92,{maxHeight:px(236),minHeight:px(104)})),give]),
    control('grow-before',269,[box(4,fixed(92,{maxHeight:px(219)})),box(1,{height:'fill'})]),
    control('fill-min',205,[box(1,{height:'fill',minHeight:px(151)}),two]),
    control('forward',290,[box(9,move),blank]),
    control('continued',328,[give,box(13,move)]),
    control('between',352,[give,box(12,move),capped]),
    control('top-pin',359,[box(1,fixed(113,{pin:true})),two,five]),
    control('two-pins',367,[box(1,fixed(113,{pin:true})),give,two,box(0,fixed(141,{pin:true}))]),
    control('pinned-yield',305,[box(1,fixed(93,{pin:true})),give,two]),
    control('fixed-empty',157,[blank,blank,box(1)]),
    control('exact',265,[give,two]),
    control('tolerance',264.77,[give,two]),
  ];
}
export function run(p,src,assets){
  capture(p,assets,cases(),['fits','two-donors','minimum-all']);
}
