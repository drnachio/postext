// Read one illustration from an existing retained document. The
// independently captured 1.x sheet projection owns the expected values.
import {strict as assert} from 'node:assert';
import {isDeepStrictEqual} from 'node:util';
import {units} from './reflow-inputs.mjs';

export function inspectStill(s,control,expected,notices,baseline,key){
  const [page,index]=s.target('ship',true).location;
  const f=s.fragment(page,index);
  const image=f.object;
  const original=control.art.pictures[0];
  const wanted={pages:control.pages,page:original.page,frame:original.frame,
    body:original.body,alt:original.alt,crop:original.crop,lines:original.lines,float:original.float};
  const read={pages:s.summary().pages,page,frame:f.bounds.map(units),
    body:image.bounds.map(units),alt:image.alt,crop:image.crop?.map(units)??null,
    lines:f.lines.map(l=>[l.role==='resourceNote'?'note':l.role,l.text,l.bounds.map(units),units(l.baseline)]),
    float:f.floating};
  assert.equal(image.kind,'image');
  assert.equal(image.id,'ship');
  assert.deepEqual(s.page(page).fragments[index].object,image);
  const geometry=isDeepStrictEqual(read,wanted);
  const warnings=isDeepStrictEqual(expected,notices);
  const overs=s.diagnostics().filter(d=>d.code==='frame-overflow');
  if(!baseline){
    assert.deepEqual(read,wanted,key);
    assert.deepEqual(notices,expected,key);
    const [,top,,depth]=control.art.sheets[page][2];
    const [,y,,height]=original.frame;
    assert.equal(overs.length,Number(y<top||y+height>top+depth),key);
    for(const d of overs)assert.equal(d.page,page,key);
  }
  return {geometry,warnings,overflows:overs.length};
}
