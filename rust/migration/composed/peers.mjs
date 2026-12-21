// #2551. A short frame can reduce the pictures set by its neighbours.
// Compare the physical resources independently of the resulting text.
import { capturePictures } from './pictures.mjs';

const px=value=>({value,unit:'px'});
const place=(x,y,to='container',edge='top-left')=>({
  anchor:{to,edge},offset:{x:px(x),y:px(y)},
});
const story=(slot,text)=>':::frame{slot='+slot+'}\n'+text+'\n:::';
const passage=n=>Array.from({length:n},(_,i)=>'River '+(i+1)+'.').join('  \n');
const picture=(id,extra={})=>({id,typeId:extra.caption||extra.note?'figure':'map',kind:'svg',caption:'',createdAt:0,updatedAt:0,
  svg:{fileId:id+'.svg',width:840,height:420},placement:{position:'here'},...extra});
const resource=name=>'::resource{id="'+name+'" slot="'+name+'"}';

function sheet(key,opts={}){
  const {height=352,width=420,lines=4,group={},map={},keyFrame={},extra={},spread=false,
    before=false,two=false,lead=false,after=false,apart=false,other=false,asset={},fit={},reverse=false}=opts;
  const frames=[],stories=[],resources=[picture('lake',asset)];
  if(lead){
    frames.push({name:'title'});
    stories.push(story('title','Regions.'));
  }
  frames.push({name:'lake',...map});
  stories.push(resource('lake'));
  if(two){
    frames.push({name:'valley',width:px(260)});
    stories.push(resource('valley'));
    resources.push(picture('valley'));
  }
  const legend={name:'legend',fit,...keyFrame};
  const text=story('legend',passage(lines));
  if(before){
    frames.unshift(legend);
    stories.unshift(text);
  }else{
    frames.push(legend);
    stories.push(text);
  }
  const members=frames.map(f=>f.name);
  if(reverse)frames.reverse();
  const placement={...place(40,70),size:{width:px(width),height:px(height)}};
  const g={name:'sheet',kind:'stack',frames:members,gap:px(12),placement,...group};
  const groups=[g];
  if(apart){
    g.frames=members.filter(n=>n!=='legend');
    Object.assign(legend,{height:px(130),width:px(230),placement:place(560,75)});
  }
  if(after){
    frames.push({name:'detail',width:px(234),placement:place(20,0,'#legend','right-of')});
    stories.push(story('detail','Limits.'));
  }
  if(other){
    frames.push({name:'shoal'});
    groups.push({name:'other',kind:'stack',frames:['shoal'],
      placement:{...place(690,65),size:{width:px(250),height:px(400)}}});
    stories.push(resource('shoal'));
    resources.push(picture('shoal'));
  }
  const template={id:'p',area:'trim',spread,gutter:px(40),frames,groups};
  return {key,markdown:'::::page{template=p'+(spread?' spread':'')+'}\n'+stories.join('\n\n')+'\n::::',
    resources,config:{pageTemplates:[template],page:{width:px(1020),height:px(1260)},
      resourceTypes:[{id:'map',name:'Map',shortLabel:'',numberingTemplate:'',captionPrefix:'',
        resetOn:'never',counterFormat:'decimal',defaultPlacement:{position:'here'}}],
      header:{elements:[]},footer:{elements:[]},layout:{layoutType:'single'},
      bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false},fontSize:px(28),
        lineHeight:px(40),firstLineIndent:px(0),textAlign:'left'},...extra}};
}


// Two independent instances. Only the legend for the lake is short.
// In a grid the legend is the child of the repeated main frame.
function pair(key,kind,disabled=false){
  const input=sheet(key);
  const defs=input.config.pageTemplates;
  const page=defs[0];
  const [lake,legend]=page.frames;
  legend.fit={scaleImages:!disabled};
  legend.maxHeight=px(130);
  const [g]=page.groups;
  const placement={...place(40,70),size:{width:px(852),height:px(1080)}};
  const item=(id,n)=> {
    const body='::resource{id="'+id+'"}';
    const text=story('legend',passage(n));
    if(kind==='grid')return story('lake',body+'\n\n'+text);
    return ':::module{template="unit"}\n'+story('lake',body)+'\n\n'+text+'\n:::';
  };
  if(kind==='grid'){
    Object.assign(legend,{placement:place(0,12,'#lake','below')});
    page.groups=[{name:'units',kind:'grid',repeat:{frames:g.frames},columns:2,columnGap:px(12),placement}];
  }else{
    page.frames=[];
    page.groups=[{name:'units',modules:true,kind:'grid',columns:2,columnGap:px(12),placement}];
    const groups=[];
    if(kind==='stack')groups.push({name:'inside',kind:'stack',frames:g.frames,gap:px(12)});
    else Object.assign(legend,{placement:place(0,12,'#lake','below')});
    defs.push({id:'unit',role:'module',frames:[lake,legend],groups});
  }
  input.markdown='::::page{template=p}\n'+item('lake',4)+'\n\n'+item('shore',2)+'\n::::';
  input.resources.push(picture('shore'));
  return input;
}

export function cases(){
  return [
    sheet('ample',{height:480}),sheet('sibling'),sheet('two',{two:true,height:480}),
    sheet('two-labels',{two:true,height:537,asset:{caption:'Highlands.'}}),
    sheet('lead',{lead:true,height:404}),sheet('after',{after:true}),sheet('other',{other:true}),
    sheet('apart',{apart:true}),sheet('before',{before:true}),sheet('reverse',{reverse:true}),
    sheet('columns',{lines:8,keyFrame:{columns:2,columnGap:px(20)}}),
    sheet('spread',{spread:true,width:1480,height:870,map:{crossGutter:true},
      lines:8,keyFrame:{width:px(420),columns:2,columnGap:px(20)}}),
    sheet('shortage',{height:293}),sheet('disabled',{fit:{scaleImages:false}}),
    sheet('lower',{height:289,fit:{imageMinScale:.5}}),sheet('minimum',{fit:{imageMinScale:.913}}),
    sheet('none',{fit:{imageMinScale:1}}),sheet('text-fixed',{fit:{shrinkText:false}}),
    sheet('different',{map:{fit:{scaleImages:false}}}),sheet('limit',{map:{fit:{imageMinScale:.99}}}),
    sheet('both',{height:308,map:{maxHeight:px(186)},fit:{imageMinScale:.62}}),
    sheet('both-reverse',{height:308,map:{maxHeight:px(186)},fit:{imageMinScale:.62},reverse:true}),
    sheet('fixed',{keyFrame:{height:px(135)}}),sheet('grow',{height:430,keyFrame:{height:px(135),maxHeight:px(180)}}),
    sheet('cap',{keyFrame:{maxHeight:px(132)}}),sheet('floor',{map:{minHeight:px(196)}}),
    sheet('padded',{height:370,map:{padding:{top:px(8),bottom:px(10)}}}),
    sheet('shrink',{map:{shrink:1}}),sheet('fill',{keyFrame:{height:'fill'}}),
    sheet('caption',{height:410,asset:{caption:'Highlands.'}}),
    sheet('note',{height:457,asset:{note:'Sea level.'}}),
    sheet('labels',{height:463,asset:{caption:'Marsh.',note:'Water.'}}),
    sheet('crop',{asset:{crop:{x:.08,y:.08,width:.8,height:.8}}}),
    sheet('rtl',{extra:{direction:'rtl'}}),sheet('continued',{keyFrame:{overflow:{continueIn:'next-page',mark:false}}}),
    sheet('prefer-fit',{keyFrame:{overflow:{continueIn:'next-page',mark:false}},fit:{preferContinue:false}}),
    ...['grid','stack','module'].flatMap(kind=>[pair(kind,kind),pair(kind+'-disabled',kind,true)]),
    ...['left','right','center'].map(align=>sheet(align,{asset:{placement:{position:'here',align}}})),
    ...[318,339.49,339.5,339.51,340,350,361,371,376.24,376.25,376.26,381.49,381.5,381.51,382].map(
      height=>sheet('height-'+height,{height})),
  ];
}

export function run(p,src,assets) {
  capturePictures(p,assets,cases(),['ample','sibling','two','spread','shortage']);
}
