// Additional invalid inputs. Use only the original public validator.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const mm=value=>({value,unit:'mm'});
const anchor=to=>({anchor:{to,edge:'left'}});
const cases=[
  {pageTemplates:[{id:'p',areea:'foo',area:'trimm',page:{sizePreset:'21x29',width:0,height:mm(-1),extra:1,margins:{morror:true}},
    frames:[{name:'a',verticalAlign:'midlde',ovrelap:false,'quote~/':'b',grid:{column:1},fit:{shrinkTex:true},next:'alpha'},
      {name:'alpha',style:'not',writingMode:'vertical-lr',takes:'h9',direction:'LR',growWith:['alpha','alph','b','','  ',0]},
      {name:'β',look:{backgroun:1,body:{letterSpace:1,colour:true}},placement:{ancor:1,offset:{z:0},size:{width:{to:'#bad',edeg:'center'}}}}],
    variants:{retco:{},recto:{footer:{elements:[{parity:'even'}]}}}}]},
  {pageTemplates:[{id:'p',frames:[{name:'b',width:mm(4),minWidth:mm(10),maxHeight:mm(5),placement:{...anchor('page'),size:{height:mm(11)}}},
      {name:'c',width:{value:2,unit:'em'},maxWidth:{value:20,unit:'px'},overflow:{continueIn:'template:q'}}]}]},
  {pageTemplates:[{},null,0,{id:'x',extends:'xy'},{id:'x',frames:[{}]},{id:'y',extends:'z'},{id:'z',extends:'y'},{id:'w',extends:'z'}]},
  {pageTemplates:[{id:'p',groups:[{name:'g',kind:'rows',align:'space-btween',rowAlign:'top',columns:0,repeat:{max:-1},
      modules:0,within:'a',templates:['x'],overflow:{continueIn:'other'}},
    {name:'h',kind:'row',modules:true,within:'h',frames:['a','b'],repeat:{max:1},templates:[3]},
    {name:'j',modules:true,within:'k',templates:['x']},{name:'k',modules:true,within:'j'}]}]},
  {pageTemplates:[{id:'mod',role:'module',width:{percent:-3},grow:-1,shrink:false,page:{},area:'trim',header:false,spread:true,
     gutter:mm(1),variants:{},overflowTemplate:'p',groups:[{name:'nested',modules:true}]},{id:'p',width:'fill',grow:2,shrink:1}]},
  {pageTemplates:[{id:'p',frames:[{name:'a',placement:anchor('#g'),next:'b'},{name:'b',overflow:{continueIn:'#a'}},
    {name:'other',next:'othr'},{name:'port',style:'mote'}],groups:[{name:'g',frames:['a','b','othr']}],
    decoration:{elements:[{kind:'box',placement:anchor('#othr')},{kind:'connector',from:{to:'#gh'},to:[{to:'#a'},{to:'#bad'}]}]}}]},
  {labelStyles:[{}, {id:'body',fontStyle:'italics',textTransform:'upper',border:{widt:1},overlap:'deny',writingMode:'unknown',
    leader:{routing:'arc',opacity:1.6,startCap:'start',endCap:'nonee'},kind:'wrong',align:'left'}],
    frameLooks:[{}, {id:'flip',bg:true,marker:{rule:{weight:1}}}],
    resources:[{id:'map',anchors:[{style:'bod',labelAt:{x:1},leader:'foo'},{leader:{opacity:'opaque'}}]}]},
  {calloutStyles:[{id:'pull'}],htmlViewer:{overrides:{
    pageTemplates:[{id:'screen',frames:[{name:'A',style:'pull'},{name:'B',style:'not'}]}],frameLooks:[{id:'a',label:{x:1}}]}}},
];
for(const {resources=[],...config}of cases){
  const warnings=p.validatePageTemplates(config,{resources});
  console.log(JSON.stringify({config,resources,warnings}));
}
