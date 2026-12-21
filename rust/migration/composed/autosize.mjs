// An accepted shrink step can change an automatic height and the
// physical origin of every frame anchored to it (#2556).
import {capture} from './spacing.mjs';
import {box,attach} from './ribbons.mjs';

const px=value=>({value,unit:'px'});
const title='Reeds at sunset';
const place=(to,edge,x,y)=>({anchor:{to,edge},offset:{x:px(x),y:px(y)}});
const fit={minScale:.65};
const body=(name,text)=>':::frame{slot='+name+'}\n'+text+'\n:::\n\n';

export function cases(){
  const examples=[];
  for(const [code,rtl]of [['ltr',false],['rtl',true]]){
    const add=(name,room,override={},options={})=>{
      const item=box(code+'-'+name,'horizontal-tb',{title,rtl,...options,
        frame:{fit,placement:place('container','top-left',93,1960-room),...override}});
      examples.push(item);
      return item;
    };
    for(const room of [135,153,167,179,187,190,195,196,197,225]){
      add('auto-'+room,room);
      add('declared-'+room,room,{height:'auto'});
      add('fixed-'+room,room,{height:px(room)});
      add('bottom-'+room,room,{placement:place('container','bottom-left',93,room-1960)});
    }
    add('disabled',167,{fit:{shrinkText:false}});
    add('floor',167,{fit:{minScale:.9}});
    add('minimum',167,{minHeight:px(166)});
    add('maximum',380,{maxHeight:px(167)});
    add('fill',167,{height:'fill'});
    add('placed',167,{placement:{...place('container','top-left',93,1793),size:{height:px(167)}}});
    add('plain',155,{}, {title:'',tab:''});
    add('multi',232,{}, {title:'Small streams flowing from beneath a glacier to water the olive groves',size:370});
    add('turned',167,{rotate:30});
    add('end',167,{}, {label:{position:'bottom-right',offset:px(19)}});
    for(const [key,room] of [['short',153],['fit',167],['long',225]]){
      // A reference to the bottom of the fitted frame. Its negative
      // offset keeps the second card on this page even on overflow.
      const following=add('below-'+key,room);
      following.config.pageTemplates[0].frames.push({name:'tail',style:'pond',width:px(360),height:px(99),
        placement:place('#body','below',604,-121)});
      following.markdown=following.markdown.replace(/\n::::$/,'\n\n'+body('tail','At the shore.')+'::::');

      // One member of a stack owns the top edge of its neighbour.
      const beside=add('beside-'+key,room,{placement:place('#lead','right-of',30,0)});
      const template=beside.config.pageTemplates[0];
      template.frames.unshift({name:'lead',style:'pond',height:px(105),width:px(336)});
      template.groups=[{name:'column',kind:'stack',frames:['lead'],
        placement:{...place('container','top-left',64,1960-room),size:{width:px(336),height:px(109)}}}];
      beside.markdown=beside.markdown.replace(':::frame',body('lead','Lake.')+':::frame');
    }
  }
  return examples;
}

export function run(p,src,assets){
  capture(p,assets,cases(),['ltr-auto-167','ltr-below-fit','rtl-beside-fit'],attach);
}
