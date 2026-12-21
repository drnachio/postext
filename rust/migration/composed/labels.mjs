// Compare the text consumers actually see. Target numbering, caption
// prefix and reference label have independent rules.
import { capturePictures, cases as pictures } from './pictures.mjs';

const px=value=>({value,unit:'px'});
const base=pictures().find(x=>x.key==='no-wrap');
const kind={id:'plate',shortLabel:'Pl.',name:'Plate',captionPrefix:'Plate',
  numberingTemplate:'{n}',counterFormat:'decimal',resetOn:'never',defaultPlacement:{position:'here'}};
const refs=['',' style=full',' style=number',' case=upper',' text="here"'].map(
  a=>'See :ref{id="pic"'+a+'} today.').join('  \n');
function sample(key,options={}){
  const item=structuredClone(base);
  const {config,resources}=item;
  const {def={},typeId='plate',catalog=[{...kind,...def}],style={},text='Highlands.',note='',extra={},body=refs}=options;
  item.key=key;
  if(catalog!==null)config.resourceTypes=catalog;
  config.captionStyle=style;
  Object.assign(config,extra);
  Object.assign(resources[0],{caption:text,note,typeId});
  item.markdown='::::page{template=p}\n:::frame{slot=body}\n'+body+'\n:::\n\n::resource{id="pic" slot="mask"}\n::::';
  const [main,image]=config.pageTemplates[0].frames;
  const place=x=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(95)}});
  Object.assign(main,{width:px(516),height:px(830),placement:place(32)});
  Object.assign(image,{width:px(510),height:px(1030),placement:place(600),fit:{scaleImages:false}});
  return item;
}

export function cases(){
  const sep={labelNumberGap:'-',labelSeparator:' / '};
  return [
    sample('plate'),sample('built-in',{catalog:null,typeId:'figure'}),
    sample('unknown',{typeId:'figure'}),sample('empty',{catalog:[]}),
    sample('unlisted',{catalog:null,typeId:'plate'}),sample('unnumbered',{catalog:null,typeId:'unnumbered'}),
    sample('bare',{def:{captionPrefix:''}}),sample('bare-description',{def:{captionPrefix:''},text:''}),
    sample('no-description',{text:''}),sample('note',{def:{captionPrefix:''},note:'River.'}),
    sample('none',{def:{captionPrefix:'',numberingTemplate:''}}),
    sample('short',{def:{shortLabel:''}}),sample('long',{def:{name:''}}),
    sample('separators',{style:sep}),sample('per-type',{def:{captionStyle:sep}}),
    sample('own',{style:{labelLine:'own'}}),sample('own-no-counter',{def:{numberingTemplate:''},style:{labelLine:'own'}}),
    sample('punctuated',{def:{numberingTemplate:'',captionPrefix:'Pl.  '},style:sep}),
    sample('label-alone',{text:'',def:{numberingTemplate:'',captionPrefix:'Plate'}}),
    sample('per-type-no-counter',{def:{numberingTemplate:'',captionStyle:sep}}),
    sample('missing-caption',{typeId:'figure',text:'',note:'River.'}),
    ...['Plate','Plate   ','   ','Pl.','Pl:','Pl!','Pl?','Pl…','Pl。','Pl．','Pl：','Pl！','Pl？','Pl—'].map(
      (captionPrefix,i)=>sample('prefix-'+i,{def:{numberingTemplate:'',captionPrefix}})),
  ];
}

export function run(p,src,assets) {
  capturePictures(p,assets,cases(),['plate','unknown','bare','punctuated','prefix-0']);
}
