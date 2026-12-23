// Check raw shares and resolved values independently of body line
// fitting. A one-letter paragraph fits even at the 1% minimum.
import assert from 'node:assert/strict';
import {callouts as regular} from './columns.mjs';
import {p} from './faces.mjs';
import {project} from './projection.mjs';

const cases=[
  ['default'],['exact',1],['atMax',91.5],['nearMax',91.499],['above',91.501],
  ['zero',0],['negative',-15],['hundred',100],['high',120],['half',0.5],
  ['decimal',12.375],['close',0.99999],['zeroText','0'],['text','35'],
  ['spaces',' 27.5 '],['percent','33%'],['word','wide'],['empty',''],['blank','  '],
  ['exp','1e1'],['nonfinite','Infinity'],['large','1e999'],['hex','0x20'],
  ['smallGutter',98,1],['noGutter',99,0],['rounded',120,12.345],
  ['inactive',120,10,'double'],['single',-5,0,'single'],
  ['heading',95,30,'single',85],['clamped',95,30,'single',95],
  ['both',95,30,'oneAndHalf',95],['invalid','wide',30,'oneAndHalf','broad'],
];
const pt=value=>({value,unit:'pt'});
export function* callouts(sample){
  const base=regular(sample).next().value;
  let count=0;
  for(const [name,value,gap=30,type='oneAndHalf',section] of cases)for(const role of ['text','floats']){
    const config=structuredClone(base.config);
    delete config.calloutStyles;
    config.page.width=pt(440);config.page.height=pt(162);
    config.layout={layoutType:type,gutterWidth:pt(gap),sideColumnRole:role};
    if(value!==undefined)config.layout.sideColumnPercent=value;
    if(section!==undefined)config.headingStyles=[{id:'plain'},{
      id:'notes',margins:{left:pt(100),right:pt(60)},
      layout:{layoutType:'oneAndHalf',sideColumnPercent:section},
    }];
    const key='shares/'+name+'/'+role;
    const row=sample({key,markdown:'i',resources:[],config},0,'i\n\n');
    row.inspectShares=true;
    count++;yield row;
  }
  assert.equal(count,64);
}
export function placed(doc){
  const issues=(doc.configWarnings??[]).filter(w=>w.kind==='sideColumnPercentClamped');
  const columns=doc.pages.flatMap(page=>page.columns.map(c=>[c.index,c.kind??'text']));
  return {frames:project(doc).columns,columns,issues,
    messages:issues.map(w=>[w.kind,p.formatWarning(w)])};
}
