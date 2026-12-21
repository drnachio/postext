// Reflow step #858 shrinks the picture and leaves its caption at type
// size. Check its physical destination independently of the placeholder.
import { writeFileSync } from 'node:fs';
import { capture } from './spacing.mjs';
import { geometry } from './objects.mjs';
import { cases as exclusions } from './exclusions.mjs';

const px=value=>({value,unit:'px'});
const source=exclusions().find(c=>c.key==='picture-short');
function trial(key,opts={}) {
  const item=structuredClone(source);
  const {config,resources}=item;
  const picture=resources[0];
  const frame=config.pageTemplates[0].frames[1];
  item.key=key;
  const {height=136,min=.3,fit={},extra={},resource={},frameProps={},below=false,above=false}=opts;
  if(height===null)delete frame.height;
  else frame.height=px(height);
  frame.fit={imageMinScale:min,...fit};
  Object.assign(frame,frameProps);
  Object.assign(config,extra);
  Object.assign(picture,resource);
  if(opts.bitmap){
    const {width=400,height=400,resolution=200}=opts.bitmap;
    Object.assign(picture,{kind:'bitmap',bitmap:{fileId:'image.png',format:'png',width,height,resolution}});
    delete picture.svg;
  }
  if(opts.align)picture.placement.align=opts.align;
  if(above||below)item.markdown=item.markdown.replace('::resource{id="pic" slot="mask"}',
    ':::frame{slot=mask}\n'+(above?'Map.\n\n':'')+'::resource{id="pic"}'+(below?'\n\nA river.':'')+'\n:::');
  return item;
}

export function cases(){
  const controls=[
    trial('natural',{height:null}),trial('tall',{height:800}),trial('minimum',{height:70}),
    trial('disabled',{fit:{scaleImages:false}}),trial('minimum-one',{min:1}),
    trial('default',{min:undefined}),trial('precise',{min:.343}),
    trial('contour'),trial('box',{frameProps:{wrap:'box'}}),
    trial('no-wrap',{frameProps:{exclude:'none'}}),
    trial('padded',{frameProps:{padding:{left:px(8),top:px(7),bottom:px(8),right:px(4)}}}),
    trial('auto-grow',{frameProps:{maxHeight:px(430)}}),
    trial('crop',{resource:{crop:{x:.15,y:.07,width:.6,height:.45}}}),
    trial('crop-tall',{resource:{crop:{x:.25,y:.07,width:.4,height:.87}}}),
    trial('note',{resource:{note:'Wet.'},height:220}),
    trial('caption',{resource:{caption:'Port.'},height:240}),
    trial('caption-above',{resource:{caption:'Bay.'},height:260,extra:{captionStyle:{position:'above'}}}),
    trial('padded-legend',{resource:{caption:'Sea.'},height:280,extra:{captionStyle:{
      backgroundEnabled:true,padding:px(7),fontSize:px(19),lineHeight:px(28)}}}),
    trial('many-lines',{height:343,resource:{caption:'Rivers and canals in the south of the country.'}}),
    trial('text-above',{above:true,height:250}),trial('text-below',{below:true,height:250}),
    trial('inline',{above:true,below:true,height:325}),
    trial('centered',{height:223,frameProps:{verticalAlign:'center'}}),
    trial('bottom',{height:228,frameProps:{verticalAlign:'bottom'}}),
    trial('rotated',{height:236,frameProps:{rotate:23}}),
    trial('left-edge',{height:180,frameProps:{placement:{anchor:{to:'container',edge:'top-left'},offset:{x:px(72),y:px(80)}}}}),
    trial('wide-bitmap',{bitmap:{width:800},height:124}),trial('small-bitmap',{bitmap:{width:70,height:70,resolution:300},height:100}),
    trial('missing-contour',{bitmap:{},resource:{contour:undefined}}),
  ];
  for (const height of [120,124,127,129,133,133.39,133.4,133.41,134,147,211,245,259.49,259.5,260]){
    controls.push(trial('height-'+height,{height}));
  }
  for(const align of ['left','center','right']){
    for(const direction of ['ltr','rtl']){
      for(const kind of ['bitmap','svg']){
        controls.push(trial([kind,align,direction].join('-'),{align,bitmap:kind==='bitmap',extra:{direction}}));
      }
    }
  }
  return controls;
}

export function run(p,src,assets) {
  capturePictures(p,assets,cases(),['tall','contour','inline']);
}

export function capturePictures(p,assets,inputs,timed) {
  const fields=[];
  capture(p,assets,inputs,timed,(_,doc)=>{
    const key=inputs[fields.length].key;
    const items=[];
    const blocks=new Map(doc.blocks.map(b=>[b.id,b]));
    for(const page of doc.pages)for(const f of page.composed?.frames??[])for(const id of f.blockIds){
      const block=blocks.get(id);
      if(block?.resourceBlock)items.push(geometry(p,page,f,block));
    }
    if(items.length!==inputs[fields.length].resources.length)throw Error(key+' placed '+items.length+' pictures');
    fields.push({key,items});
  });
  writeFileSync(assets('fields.ndjson'),fields.map(v=>JSON.stringify(v)+'\n').join(''),{flag:'wx'});
}
