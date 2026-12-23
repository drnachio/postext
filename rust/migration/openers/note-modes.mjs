// Feed the same note passages to all four hosts. Include both axes:
// in 1.x only vertical books can defer a note to the facing page.
import assert from 'node:assert/strict';
import {callouts as notes,placed as project} from './column-notes.mjs';

export function* callouts(sample){
  const templates=[...notes(sample)];
  const page=':::pagebreak';
  const lines=(...a)=>a.join('\n\n');
  let count=0;
  for(const vertical of [false,true])for(const placement of ['spread','column']){
    const base=templates.find(r=>r.key==='notes/flow/'+(vertical?'':'horizontal-')+'deferred');
    const config=structuredClone(base.config);
    const mode=(vertical?'vertical':'horizontal')+'/'+placement;
    config.footnotes={placement};
    for(const numbering of [undefined,'chapter','document','page','column','spread']){
      const settings=structuredClone(config);
      if(numbering)settings.footnotes.numbering=numbering;
      for(const tail of [false,true]){
        const rows=['Marée.','One[^a].',page,'Shore[^b].','Road[^c].'];
        if(tail)rows.push(page,'East[^d].','After.');
        const markdown=lines(...rows,'[^a]: First.','[^b]: Second.','[^c]: Third.',...(tail?['[^d]: Fourth.']:[]));
        const key='modes/'+mode+'/'+(numbering??'default')+(tail?'-next':'-end');
        const row=sample({key,markdown,resources:[],config:settings},markdown.indexOf('Shore'),'New context.\n\n');
        row.inspectModes=true;
        count++;yield row;
      }
    }
    for(const uprightDigits of [0,1,2])for(const markerPosition of ['inline','superscript']){
      for(const n of [1,10]){
        const settings=structuredClone(config);
        settings.footnotes={placement,markerPosition,numbering:'chapter'};
        settings.cjk={uprightDigits};
        settings.page[vertical?'width':'height'].value=460;
        const refs=Array.from({length:n},(_,i)=>'[^n'+(i+1)+']');
        const markdown=lines('Marée.',refs.map((r,i)=>(i+1===n?'Shore':'A')+r+'.').join(' '),'After.',
          ...refs.map(r=>r+': Note.'));
        const key='modes/'+mode+'/'+markerPosition+'-'+n+'-'+uprightDigits;
        // Move a digit against the marker without changing the note number.
        const row=sample({key,markdown,resources:[],config:settings},markdown.indexOf('Shore')+5,'7');
        row.inspectModes=true;
        count++;yield row;
      }
    }
  }
  assert.equal(count,96);
}

export function placed(doc){
  const {placement,numbering}=doc.config.footnotes;
  const configWarnings=doc.configWarnings??[];
  for(const warning of configWarnings)assert.deepEqual(warning,
    {kind:'unknownConfigValue',path:'footnotes.placement',value:'spread',used:'column'});
  return {...project(doc),resolved:[placement,numbering],configWarnings};
}
