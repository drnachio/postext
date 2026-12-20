// Compare the measure at each story handoff, including a cut in the
// middle of a paragraph beside an obstacle in a later receiver.
import {capture} from './spacing.mjs';

const px=value=>({value,unit:'px'});
const pos=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
export const passage=[
  'A little after six, the beekeeper climbs the iron stairs to the roof. The air is still cool. Above the last chimney the sun makes a long path across the glass.',
  'The first thing she does is check the water. In a dry week a hive can empty one of the blue trays before noon. Above the tanks she has put a row of wooden screens.',
  'At first there were complaints. One woman said the bees were landing on her washing. The beekeeper went round with a jar of honey and offered to turn the entrances towards the old courtyard.',
  'One busy May morning the whole colony took off and settled in a tall tree. With a ladder and an empty box she brought the swarm home.',
];
const lead=':::paragraphs{style=first}\n'+passage[0]+'\n:::\n\n'+passage.slice(1).join('\n\n');
const rich=passage.map(p=>p.replace(/(\w+ \w+) (\w+ \w+)/,'*$1* **$2**')).join('\n\n');
const forced=passage.join('  \n');
const plain=passage.join('\n\n');

export function sample(key,where='second',o={}){
  const {w=456,h=210,dx=0,dy=0,aw=146,ah=125,gap=12,next='end',pieces=2,body={},text=plain,
    explicit=false,before=false,marks=false,rotate=0,settings={},wrap,empty=false,secondTop=52,firstTop=52,extra={},side=0,push=true}=o;
  const turn=next!=='end';
  const boxes=[
    {name:'body',flow:!explicit,next:'b',width:px(456),height:px(h),placement:pos(56,firstTop)},
    {name:'b',width:px(w),height:px(pieces>2||turn?294:1410),placement:pos(606,secondTop)},
  ];
  if(pieces>2){
    boxes[1].next='c';
    boxes.push({name:'c',width:px(410),height:px(turn?336:1460),placement:pos(1228,64)});
  }
  if(turn)boxes.at(-1).overflow={continueIn:next==='repeat'?'next-page':'template:q',mark:marks};
  const pushFrame=(id,x,y,width=aw,height=ah)=>({name:id,width:px(width),
    height:px(height),placement:pos(x,y),layer:2,...(push?{exclude:'push'}:{}),wrap,rotate});
  const first=pushFrame('one',56+dx,firstTop+dy);
  const two=pushFrame('two',606+dx+(side?w-aw:0),secondTop+dy);
  const three=pushFrame('three',1228+dx,64+dy);
  const border=pushFrame('border',451+dx,firstTop+dy,272,ah);
  const both=[first,two],all=[first,two,three];
  const masks=({none:[],first:[first],second:[two],third:[three],border:[border],both,all,
    multiple:[two,pushFrame('corner',606+w-115,secondTop+108,115,192)]})[where];
  const frames=before?[...masks,...boxes]:[...boxes,...masks];
  const q={id:'q',area:'trim',frames:[{name:'rest',flow:true,width:px(620),height:px(1410),placement:pos(73,80),
    overflow:{continueIn:'next-page',mark:false}}]};
  const sections=masks.map(m=>':::frame{slot='+m.name+'}\n“Sky”\n:::').join('\n\n');
  const main=explicit?':::frame{slot=body}\n'+text+'\n:::':text;
  return {key,config:{page:{width:px(1830),height:px(1820)},locale:'en',
    layout:{layoutType:'single',wrap:{gap:px(gap)}},header:{elements:[]},footer:{elements:[]},
    bodyText:{fontFamily:'EB Garamond',fontSize:px(30),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',
      snapToGrid:false,hyphenation:{enabled:false},...body},
    paragraphStyles:[{id:'first',dropCap:{lines:3}}],pageTemplates:[{id:'p',area:'trim',frames,...extra},q],...settings},
    resources:[],markdown:'::::page{template=p}\n'+(sections&&!empty?sections+'\n\n':'')+main+'\n::::'};
}
export function cases(){
  const data=[];
  for(const name of ['end','repeat','template']){
    const make=(key,where,opts={})=>data.push(sample(name+'-'+key,where,{next:name,...opts}));
    for(const side of ['none','first','second','border','both','multiple'])make(side,side);
    make('explicit','second',{explicit:true});
    make('empty','second',{empty:true});
    make('before','second',{before:true});
    make('ignored','second',{push:false});
    make('right','second',{side:1});
    make('below','second',{dy:127});
    make('late','second',{dy:830});
    make('step','second',{secondTop:207,dy:74,gap:0});
    make('narrow','second',{w:310});
    make('wide','second',{w:622});
    make('indents','second',{body:{firstLineIndent:px(50),indent:px(24),paragraphSpacing:px(17)}});
    make('forced','second',{text:forced});
    make('rich','second',{text:rich});
    make('initial','border',{text:lead});
    make('rtl','second',{settings:{direction:'rtl'}});
    make('reverse','border',{settings:{direction:'rtl'}});
    make('spanning','first',{dy:133,ah:440});
    make('crossing','second',{dy:-80,gap:20,dx:-30});
    make('rotated','second',{rotate:17});
    make('contour','border',{wrap:'contour'});
    make('three','third',{pieces:3});
    make('three-all','all',{pieces:3,dy:121});
    make('three-both','both',{pieces:3,w:382,dy:74});
    make('empty-tail','second',{text:passage[0].slice(0,30)});
    make('short-head','second',{h:42});
    make('marks','second',{marks:true,text:rich+'\n\n'+plain});
    make('balanced','second',{body:{textAlign:'justify',optimalLineBreaking:true}});
    make('greedy','border',{body:{textAlign:'justify',optimalLineBreaking:false}});
    make('one-block','both',{text:passage.join(' ')});
    make('edge','second',{dy:126,ah:84,gap:0});
  }
  return data;
}

export function run(p,src,assets){
  capture(p,assets,cases(),['end-second','template-border','repeat-marks','end-three-both']);
}
