// Isolate authored words, captions and inner geometry from the imported
// books. Keep literal host Markdown, including escapes and hard spaces.
import { writeFileSync } from 'node:fs';
import { projectLayout } from './layout-view.mjs';
import { geometry } from './objects.mjs';

const px = value => ({value,unit:'px'});
const pt = value => ({value,unit:'pt'});
const plain = '::resource{id="relief"}';
const mark = (words,extra='') => ':::figure{resource="relief"'+extra+'}\n'+words+'\n:::';
const line = mark('::alt[The river]\n::caption[The **Aldara** and [its tributaries].]{short="River"}\n::note[First survey.]');
const type = {id:'map',name:'Map',shortLabel:'M.',numberingTemplate:'{n}',resetOn:'never',counterFormat:'decimal',captionPrefix:'Map'};
const image = {id:'relief',kind:'bitmap',typeId:'map',caption:'A river.',altText:'The valley',note:'Source: survey.',
  bitmap:{fileId:'map.png',format:'png',width:400,height:150,resolution:200},
  anchors:[{id:'sea',x:.2,y:.5}],placement:{position:'here'}};
function control(key,body=plain,captionStyle={},resourceType={},extra={},resource={}) {
  const {bodyText,...config} = extra;
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+body+'\n:::\n::::',
    resources:[{...image,...resource}],
    config:{pageTemplates:[{id:'p',frames:[{name:'body',width:px(900),height:px(2020)}]}],
      layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},
      resourceTypes:[{...type,...resourceType}],captionStyle,locale:'en',
      bodyText:{hyphenation:{enabled:false},fontFamily:'EB Garamond',fontSize:pt(10),lineHeight:pt(14),...bodyText},
      ...config}};
}
function cases() {
  const surround='Above.\n\n'+plain+'\n\nBelow.';
  const explicit={fontSize:pt(9),lineHeight:px(42),gap:px(6),
    note:{fontSize:pt(6),lineHeight:px(32),align:'right',gap:px(5)}};
  const styled={fontSize:pt(11),align:'center',labelSeparator:' / ',gap:px(17),note:{italic:true}};
  const override={captionStyle:styled};
  return [
    control('catalog'),
    control('figure-lines',line),
    control('figure-attrs',mark('',' alt="Map" caption="Water" note="Field notes."')),
    control('figure-short',mark('::caption[Lower]{short="S"}',' listCaption="Backup" caption="Upper"')),
    control('figure-empty',mark('::caption[]\n::note[]\n::alt[]')),
    control('figure-inherit',mark('::alt[Alternative]')),
    control('figure-conflict',line+'\n\n'+mark('::note[Hidden]')),
    control('reference-first',plain+'\n\n'+line),
    control('above-only',surround,{},{},{layout:{layoutType:'single',inlineResourceGap:'above'}}),
    control('no-gap',surround,{},{},{layout:{layoutType:'single',inlineResourceGapInBoxes:false}}),
    control('proportional',plain,{fontSize:pt(14)}),
    control('explicit',plain,explicit),
    control('mixed-language',mark('::caption[Río. *Le fleuve*.]\n::note[Blå älv.]'),explicit),
    control('type-override',plain,{},override),
    control('type-pinned',plain,explicit,override),
    control('note-only',plain,{}, {captionPrefix:'',numberingTemplate:''},{},{caption:''}),
    control('japanese-spacing',plain,{},{},{locale:'ja-JP'}),
    control('custom-spacing',plain,{labelNumberGap:'—',labelSeparator:' / '},{},{locale:'ja'}),
    control('above',plain,{position:'above'}),
    control('background',plain,{backgroundEnabled:true,padding:px(11)}),
    control('own-label',plain,{labelLine:'own',labelAlign:'right',align:'center'}),
    control('description-only',plain,{}, {captionPrefix:'',numberingTemplate:''},{},{note:''}),
    control('narrow',surround,{}, {},{},{placement:{position:'here',align:'right',width:px(580)}}),
  ];
}

export function run(p,src,assets) {
  const inputs=cases(), expected=[],fields=[],times=[];
  for(const {key,config,markdown,resources} of inputs) {
    const build=()=>p.buildDocument({markdown,resources},config);
    const doc=build();
    const layout=projectLayout(p,doc);
    expected.push({key,layout});
    const items=[];
    const blocks=new Map(doc.blocks.map(b=>[b.id,b]));
    for(const page of doc.pages) for(const f of page.composed?.frames??[]) {
      for(const id of f.blockIds) {
        const block=blocks.get(id);
        if (block?.resourceBlock) items.push(geometry(p,page,f,block));
      }
    }
    if (!items.length) throw Error('unplaced '+key);
    fields.push({key,items});
    if(['catalog','figure-lines','mixed-language'].includes(key)){
      const ms=[];
      for(let i=0;i<106;i++) {
        const start=performance.now();
        const value=build();
        const elapsed=performance.now()-start;
        if(value.pages.length!==doc.pages.length) throw Error(key);
        if(i>=5) ms.push(Math.round(elapsed*1e6)/1e6);
      }
      times.push({key,ms});
    }
  }
  for(const [name,rows] of Object.entries({inputs,expected,fields,times})){
    writeFileSync(assets(name+'.ndjson'),rows.map(v=>JSON.stringify(v)+'\n').join(''),{flag:'wx'});
  }
  console.log(p.activeEngineKind(),inputs.length,'figure cases',fields.flatMap(v=>v.items).length,'placements');
}
