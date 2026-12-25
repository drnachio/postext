// A story with pictures, boxes, tables or formulas gets a smaller text to
// fit its frame, and goes on to frames of another width.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const words='The river comes down from the hills and turns past the old mill before it reaches the town. ';
const text=n=>words.repeat(n).trim();
const picture=(own={})=>({id:'pic',typeId:'figure',kind:'svg',svg:{fileId:'pic.svg',width:400,height:240},
  placement:{position:'here'},createdAt:0,updatedAt:0,...own});
const cell=content=>({content});
const table={id:'tab',typeId:'table',kind:'table',placement:{position:'here'},createdAt:0,updatedAt:0,caption:'Depths of the river.',
  table:{model:{headerRowCount:1,rows:[['Month','Depth of the water','Boats'],['March','Two metres and a half','Eleven'],
    ['April','Three metres','Twenty'],['May','Two metres','Nine']].map(r=>r.map(cell))}}};
/** What stands between the paragraphs. */
export const kinds={
  picture:['::resource{id="pic"}',[picture()]],
  narrow:['::resource{id="pic"}',[picture({placement:{position:'here',width:.5,align:'center'}})]],
  legend:['::resource{id="pic"}',[picture({caption:'The mill beside the bridge, seen from the road that goes to the town.'})]],
  box:[':::callout{type=note title="A long title for the note about the river"}\n'+text(1)+'\n:::',[]],
  list:[':::callout{type=note}\n1. '+text(1)+'\n2. Boats.\n3. '+text(1)+'\n:::',[]],
  nested:[':::callout{type=note title=Outside}\nBefore.\n\n:::callout{type=tip}\n'+text(1)+'\n:::\n\nAfter.\n:::',[]],
  table:['::resource{id="tab"}',[table]],
  boxed:[':::callout{type=note}\nLook.\n\n::resource{id="pic"}\n:::',[picture()]],
  code:['```js\nconst depth = river.at("mill").depth;\nconsole.log(depth);\n```',[]],
  columns:[':::columns{count=2}\n'+text(2)+'\n:::',[]],
  cited:['Look at :ref{id="pic"} now.',[picture()]],
  mixed:['- One.\n- '+text(1)+'\n\n::resource{id="tab"}\n\n:::callout{type=note}\n'+text(1)+'\n:::',[table]],
};
const at=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const page={sizePreset:'custom',width:{value:200,unit:'mm'},height:{value:250,unit:'mm'}};
const styles=['note','tip'].map((id,i)=>({id,name:id,padding:{top:px(9),right:px(12+i*4),bottom:px(9),left:px(12)},backgroundColor:{hex:'#eef3f8',model:'hex'}}));
function sample(key,body,resources,templates,config={}){
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+body+'\n:::\n::::',resources:structuredClone(resources),
    config:{page,layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},calloutStyles:styles,
      bodyText:{hyphenation:{enabled:false}},pageTemplates:templates,...config}};
}
const body=own=>({name:'body',width:px(700),height:px(500),placement:at(40,40),fit:{minScale:.5,imageMinScale:.8},...own});
export function cases(){
  const out=[];
  for(const [name,[inner,resources]] of Object.entries(kinds)){
    const story=text(2)+'\n\n'+inner+'\n\n'+text(2);
    const add=(key,frames,{more=[],...config}={},given=story)=>
      out.push(sample(name+'-'+key,given,resources,[{id:'p',frames},...more],config));
    for(const h of [360,480,600,760])add('single-'+h,[body({height:px(h)})]);
    add('whole-pictures',[body({height:px(560),fit:{minScale:.5,scaleImages:false}})]);
    add('no-text',[body({height:px(560),fit:{shrinkText:false}})]);
    add('grows',[body({height:px(400),maxHeight:px(640)})]);
    add('first',[body({height:px(560)})],{},inner+'\n\n'+text(3));
    add('last',[body({height:px(560)})],{},text(3)+'\n\n'+inner);
    add('justified',[body({height:px(560)})],{bodyText:{textAlign:'justify'}});
    add('optimal',[body({height:px(560)})],{bodyText:{textAlign:'justify',optimalLineBreaking:true}});
    add('rtl',[body({height:px(560)})],{page:{...page,binding:'right'},direction:'rtl'});
    const two=(a,b)=>[body({height:px(a),next:'b'}),body({name:'b',width:px(b),height:px(560),placement:at(40,60+a)})];
    add('linked-same',two(260,700));
    if(name==='columns')for(const h of [300,320,345,370])add('linked-even-'+h,two(h,700));
    add('linked-narrow',two(260,430));
    add('linked-wide',[body({width:px(430),height:px(300),next:'b'}),body({name:'b',width:px(900),height:px(300),placement:at(40,400)})]);
    add('linked-early',two(60,520));
    add('linked-short',[body({height:px(260),next:'b'}),body({name:'b',width:px(560),height:px(330),placement:at(40,340)})]);
    add('next-page',[body({height:px(300),overflow:{continueIn:'next-page'}})]);
    if(name==='columns')for(const h of [330,350,380,420])add('next-page-'+h,[body({height:px(h),overflow:{continueIn:'next-page'}})]);
    add('template',[body({height:px(300),overflow:{continueIn:'template:q'}})],{more:[{id:'q',frames:[body({width:px(470),height:px(800)})]}]});
    add('stack',[body({height:'auto',placement:undefined}),{name:'foot',width:px(700),height:px(420),fit:{minScale:.9}}]
      .map(({placement,...f})=>f),{});
    out.at(-1).config.pageTemplates[0].groups=[{name:'g',kind:'stack',frames:['body','foot'],height:px(900),placement:at(40,40),gap:px(20)}];
  }
  return out;
}
export function run(p,src,assets){
  capture(p,assets,cases(),[]);
}
