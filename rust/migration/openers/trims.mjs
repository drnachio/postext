// Exercise each dimension independently, including an explicit factory
// width on an otherwise larger sheet. Keep this independent of artwork.
import {strict as assert} from 'node:assert';
import {load} from './faces.mjs';

const pt=value=>({value,unit:'pt'});
const cm=value=>({value,unit:'cm'});

export async function trims(sample){
  const {PAGE_SIZE_PRESETS}=await load('defaults/page');
  assert.equal(Object.keys(PAGE_SIZE_PRESETS).length,14);
  const markdown='# A book at sea\n\n'+
    'A little harbour receives the first edition. The maps of the coast are on the final leaf. '+
    'The type was set in winter and printed in May.\n\nThe boat reaches the island before evening.';
  const rows=[];
  for(const sizePreset of [...Object.keys(PAGE_SIZE_PRESETS),'custom']){
    const dimensions={default:{},width:{width:cm(17)},height:{height:cm(24)},
      both:{width:pt(470),height:pt(689)},columns:{}};
    for(const [name,overrides] of Object.entries(dimensions)){
      const config={locale:'en',page:{dpi:name==='columns'?150:96,sizePreset,...overrides,
        margins:{top:pt(18),bottom:pt(18),left:pt(20),right:pt(20)}},
        header:{elements:[]},footer:{elements:[]},
        layout:{layoutType:name==='columns'?'double':'single'},
        bodyText:{fontFamily:'Open Sans',fontSize:pt(11),lineHeight:pt(14),textAlign:'left',
          firstLineIndent:pt(0),hyphenation:{enabled:false}},
        headings:{fontFamily:'Open Sans',balancing:{enabled:false},levels:[
          {level:1,fontSize:pt(14),breakBefore:{enabled:false}}]}};
      const key='trim/'+sizePreset+'/'+name;
      rows.push(sample({key,markdown,resources:[],config},markdown.indexOf('little'),'very '));
    }
  }
  return rows;
}
