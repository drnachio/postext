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

// Optional, implicit types and partial records. Keep the 35 earlier
// label projects pinned independently.
export function catalogCases(){
  const item=(key,opts)=>{
    const row=sample(key,opts);
    delete row.config.bodyText.snapToGrid;
    return row;
  };
  return [
    item('bare-id',{catalog:[{id:'plate'}]}),
    item('name',{catalog:[{id:'plate',name:'View'}]}),
    item('unknown-reset',{catalog:[{id:'plate',resetOn:'missing'}]}),
    item('no-label',{catalog:[{id:'plate',name:'',numberingTemplate:''}]}),
    item('partial',{typeId:'figure',catalog:[{id:'figure'}]}),
    item('caption',{typeId:'figure',catalog:[{id:'figure',name:'Plot'}]}),
    item('suppressed',{typeId:'figure',catalog:[{id:'figure',captionPrefix:'',shortLabel:'F'}]}),
    item('custom',{typeId:'unnumbered',catalog:[{...kind,id:'unnumbered'}]}),
    item('custom-example',{typeId:'example',catalog:[{id:'example',name:'Music'}]}),
    item('custom-video',{typeId:'video',catalog:[{id:'video',name:'Reel'}]}),
    ...['en','es','de','fr','nl'].flatMap(locale=>[
      ...['unnumbered','example','video'].map(typeId=>
        item(typeId+'-'+locale,{typeId,catalog:[],extra:{locale}})),
      item('figure-'+locale,{typeId:'figure',catalog:[{id:'figure'}],extra:{locale}}),
      item('example-default-'+locale,{typeId:'example',catalog:null,extra:{locale}}),
    ]),
  ];
}

const catalog=['bare-id','partial','custom','example-en','figure-es'];

export function run(p,src,assets) {
  if(process.argv.includes('--catalog'))return capturePictures(p,assets,catalogCases(),catalog);
  capturePictures(p,assets,cases(),['plate','unknown','bare','punctuated','prefix-0']);
}
