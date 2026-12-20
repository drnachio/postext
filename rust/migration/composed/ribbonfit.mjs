// Separate the fixed frame surface from the text at a reduced scale.
import {capture} from './spacing.mjs';
import {box,attach} from './ribbons.mjs';

const px=value=>({value,unit:'px'});
const title='Reeds at sunset';
const lake='「川の上流と下流」はどれですか。川はどのように流れますか。';
export function cases(){
  const examples=[];
  for(const [prefix,mode,rtl]of [['h','horizontal-tb',false],['v','vertical-rl',false],['r','horizontal-tb',true]]) {
    const add=(name,opts)=>examples.push(box(prefix+'-'+name,mode,{...opts,rtl}));
    for(const depth of [135,153,167,179,187,190,195,196,197,225]) {
      add('fit-'+depth,{title,frame:{height:px(depth),fit:{minScale:0.65}}});
    }
    const frame={height:px(158),fit:{minScale:0.65}};
    add('label',{frame:{...frame,height:px(140)}});
    add('title',{tab:'',title,frame});
    add('multi',{title:'Small streams flowing from beneath a glacier to water the olive groves',
      frame:{...frame,height:px(232)},size:370});
    add('foot',{title,frame,label:{position:'bottom-right',offset:px(19)}});
    add('stripe',{title,frame,stripe:'top',label:{position:'bottom-end',joined:true}});
    add('grow',{title,frame:{...frame,maxHeight:px(176)}});
    add('rotated',{title,frame:{...frame,rotate:30}});
    add('fixed',{title,frame:{...frame,fit:{minScale:1}}});
    for(const w of [355,366,369,370,371,383,400])add('narrow-'+w,{size:w});
    for(const direction of ['ltr','rtl']){
      add(direction,{title,frame:{direction},size:370});
      add(direction+'-fit',{title,frame:{...frame,direction}});
    }
  }
  for(const mode of ['horizontal-tb','vertical-rl']){
    for(const [id,lead] of [['paragraph',''],['bullet','- '],['number','1. '],['later','1. 水。\n2. ']]){
      for(const char of ['「','（','川'])examples.push(box(mode+'-'+id+'-'+char,mode,{
        tab:'小川',text:lead+char+lake.slice(1),locale:'ja',size:984}));
    }
  }
  return examples;
}

export function run(p,src,assets) {
  capture(p,assets,cases(),['h-fit-167','v-multi','r-fit-187'],attach);
}
