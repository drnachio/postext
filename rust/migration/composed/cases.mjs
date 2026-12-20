// Public configuration and Markdown only, also used without the JS engine.
const px=value=>({value,unit:'px'});
const mm=value=>({value,unit:'mm'});
const size=(width=480,height=240)=>({width:px(width),height:px(height)});
const anchor=(to,edge,x=0,y=0)=>({anchor:{to,edge},offset:{x:px(x),y:px(y)}});
const flow={name:'body',flow:true,...size()};
const frame=(slot,text)=>':::frame{slot="'+slot+'"}\n'+text+'\n:::';
const page=(text,id='p')=>'::::page{template="'+id+'"}\n'+text+'\n::::';
const base={layout:{layoutType:'single'},bodyText:{hyphenation:{enabled:false}}};
const two=[{...flow,name:'left'},{name:'right',...size(),placement:anchor('#left','right-of',30)}];
const sample='How does a map show the world? The coast meets the sea.';
const multi=[frame('right','Other text.'),'The opening paragraph.','An ending.'].join('\n\n');
const pair={id:'p',frames:two};
const inherited={id:'root',name:'Foundation',grid:{columns:4,rows:6,columnGap:mm(2),rowGap:mm(1)},frames:[
  {...flow,grid:{col:1,row:1,cols:2},padding:{top:px(12),left:px(8)},fit:{minScale:0.75}},
  {name:'hidden'},{name:'aside',grid:{col:3,row:1,rows:2}},
],variants:{verso:{frames:[{name:'body',rotate:8}]}}};
export const inputs=[
  ['one',page('Text here.\n\nSecond text.'),[{id:'p',frames:[flow]}]],
  ['named',page(multi),[pair]],
  ['neighbors','Before.\n\n'+page(multi)+'\n\nAfter.',[pair]],
  ['same-slot',page(frame('right','One.')+'\n\n'+frame('right','Two.')),[pair]],
  ['headings',page('# A heading\n\n'+sample),[{id:'p',frames:[
    {name:'head',takes:'h1',width:'fill',height:'auto'},
    {...flow,placement:anchor('#head','below',0,20)},
  ]}]],
  ['grid',page(sample+'\n\n'+frame('aside','12.5 km')),[inherited,{id:'p',extends:'root',
    frames:[{name:'hidden',remove:true},{name:'body',padding:{bottom:mm(3)}}],
    variants:{recto:{frames:[{name:'aside',height:px(323)}]},verso:{frames:[{name:'aside',layer:3}]}}}]],
  ['rotation',page(multi),[{id:'p',frames:two.map((f,i)=>({...f,rotate:i?-12:33,layer:i?0:3,verticalAlign:i?'middle':'bottom'}))}]],
  ['fit',page(sample.repeat(3)),[{id:'p',frames:[{...flow,height:px(175)}]}]],
  ['columns',page(sample.repeat(5)),[{id:'p',frames:[{...flow,columns:2,width:px(960),height:px(480)}]}]],
  ['thread',page((sample+'\n\n').repeat(4)),[{id:'p',frames:[{...two[0],next:'right'},two[1]]}]],
  ['carry',page((sample+'\n\n').repeat(4)),[{id:'p',frames:[{...flow,overflow:{continueIn:'next-page'}}]}]],
  ['groups',page(multi),[{...pair,groups:[{name:'row',kind:'row',frames:['left','right'],gap:px(12),placement:{...anchor('container','top-left'),size:size(1000,330)}}]}]],
  ['spread',page(sample),[{id:'p',spread:true,gutter:mm(3),frames:[flow]}]],
  ['mixed',page('A.')+'\n\n'+page('B.','wide'),[{id:'p',frames:[flow]},
    {id:'wide',extends:'p',area:'trim',page:{width:mm(270),height:mm(110),margins:{top:mm(4),bottom:mm(6)}}}]],
  ['unknown',page('Visible.')],
  ['missing-slot',page(frame('mistake','Check me.')+'\n\nOnly text.'),[pair]],
  ['empty',page(''),[pair]],
  ['no-flow',page('Loose text.'),[{id:'p',frames:[{name:'empty'}]}]],
  ['bad-refs',page(sample),[{id:'p',frames:[{...flow,next:'no',style:'missing'},{name:'b',flow:true},{name:'b'}],
    groups:[{name:'cloud',frames:['b','bad']}],overflowTemplate:'bad'},{id:'p',frames:[]}]],
  ['cycle',page(sample),[{id:'p',extends:'sub'},{id:'sub',extends:'p'}]],
  ['anchor-cycle',page(sample),[{id:'p',frames:[{...flow,placement:anchor('#b','above')},{name:'b',placement:anchor('#body','below')}]}]],
  ['rtl',page('مرحبا بالعالم.'),[{id:'p',frames:[{...flow,direction:'rtl'}]}]],
  ['vertical',page('横書きの原稿 ABC。'),[{id:'p',frames:[{...flow,writingMode:'vertical-rl'}]}]],
].map(([key,markdown,pageTemplates=[]])=>({key,markdown,config:{...base,pageTemplates}}));

export const context={areas:{
  area:{x:22,y:24,width:186,height:242},page:{x:0,y:0,width:230,height:288},
  bleed:{x:-3,y:-3,width:236,height:294},
},dpi:25.4,emPx:4.2};

// Exercise normalization and cycles independently of layout. The values in
// this set include deliberate authoring mistakes and old project settings.
const edges=['top-left','top-center','top-right','center-left','center','center-right',
  'bottom-left','bottom-center','bottom-right','align-left','align-right','align-start',
  'align-end','right-of','left-of','above','below','align-top','align-bottom','unknown'];
const ranged=[{percent:40},{percent:0},{percent:105},'auto','fill',mm(40),{value:3,unit:'em'},px(-8),{value:48,unit:'pt'},'bad'];
const mark={id:'mark',kind:'box',placement:{...anchor('container','top-left'),size:size(5,1)}};
export const additional=[
  ...edges.map((edge,i)=>({pageTemplates:[{id:'p',frames:[
    {name:'hook',placement:anchor('#base',edge,i-10,13-i),width:ranged[i%10],height:ranged[(i+3)%10],
      minWidth:mm(7),maxHeight:mm(55),verticalAlign:'bottom',overlap:'allow'},
    {name:'base',placement:{...anchor(i%2?'page':'bleed',edge),size:{width:{percent:42},height:mm(24)}}},
  ]}]})),
  {pageTemplates:[{id:'base',area:'bleed',page:{sizePreset:'A4',margins:{top:mm(5),mirror:true}},
    header:false,footer:{elements:[]},decoration:{elements:[mark,{...mark,id:'omit'}]},frames:[
      {name:'α',minWidth:mm(8),maxWidth:mm(6),columns:2.5,growWith:['β','β'],next:'β'},
      {name:'β',flow:true,fit:{minScale:1.6},overflow:{continueIn:'next-page'}},
    ],variants:{recto:{frames:[{name:'β',verticalAlign:'justify'}]}}},
    {id:'p',extends:'base',area:'trim',decoration:{elements:[{id:'omit',remove:true},{...mark,kind:'rule'}]},
      frames:[{name:'α',grow:1,shrink:-5,priority:-3},{name:'β',optional:true,padding:{left:mm(2)}}],
      variants:{verso:{header:{elements:[]},frames:[{name:'α',remove:true}]}}}]},
  {pageTemplates:[{id:'gone',extends:'absent',overflowTemplate:'gone',frames:[{name:'a',next:'b'},{name:'b',next:'a'}]}]},
  {pageTemplates:[{id:'p',frames:[{name:'x'},{name:'y'}],groups:[
    {name:'tiles',kind:'grid',repeat:{frames:['x','y','x'],max:5},columns:2.9,gap:mm(2),rowAlign:'center'},
  ]}]},
  {pageTemplates:[{id:'p',role:'module',width:{percent:32},grow:1,shrink:0.6,
    frames:[{name:'x',next:'x',flow:true},{name:'art',exclude:'push',wrap:'contour'}],
    groups:[{name:'outer',modules:true,kind:'row',overflow:{continueIn:'next-page'}}]}]},
  {pageTemplates:[{id:'p',frames:[{name:'a',placement:anchor('#missing','above')},{name:'b',takes:'h4'}],
    groups:[{name:'a',frames:['a']},{name:'g',frames:['a','a','b']},{name:'h',frames:['g']},{name:'h'}]}]},
  {pageTemplates:[{id:'p',grid:{columns:4.5,rows:2.2},frames:[
    {name:'a',grid:{col:8,row:-1,cols:5},rules:{gap:px(2),weight:px(1),color:{hex:'#feaabb'}},style:'bad'},
    {name:'b',pin:true,crossGutter:true,grid:{col:2,row:1,rows:3},writingMode:'vertical-rl',direction:'rtl',
      look:{background:{hex:'#222222'},border:{color:{hex:'#000000'}}}},
  ]}],calloutStyles:[{id:'red'}]},
];
