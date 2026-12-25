// overlaps.mjs IN OUT: overlaps that 1.x finds on composed pages, one input a
// line, in the order of the fields of `inspectOverlaps` in the native replay.
import {readFileSync,writeFileSync} from 'node:fs';
import {p} from '../openers/faces.mjs';

const mm=v=>typeof v==='object'?v.value:v;
const change=c=>c.kind==='move'?['move',c.frame,c.dxMm,c.dyMm]:[c.kind,c.path,mm(c.value),...(c.frame?[c.frame]:[])];
const none=v=>v??null;
const details={
  frameCovered:w=>[w.coveredBy,w.overlapMm2,none(w.text),none(w.picture)],
  frameOutsideArea:w=>[w.past,none(w.target),w.excessMm,['top','right','bottom','left'].map(s=>none(w.sides[s]))],
  decorationOverlap:w=>[w.element,none(w.elementPath),w.overlapMm2,w.decorationText,none(w.text)],
  decorationPairOverlap:w=>[w.element,w.withElement,w.overlapMm2,w.direction,w.displacementMm],
};
const out=[];
for(const text of readFileSync(process.argv[2],'utf8').split('\n').filter(Boolean)){
  const r=JSON.parse(text);
  const doc=p.buildDocument({markdown:r.markdown,resources:r.resources},r.config);
  const found=(doc.contentWarnings??[]).filter(w=>details[w.kind]);
  out.push(JSON.stringify({key:r.key,control:found.map(w=>
    [w.kind,w.pageIndex,none(w.frame),details[w.kind](w),(w.proposals??[]).map(change)])}));
}
writeFileSync(process.argv[3],out.join('\n')+'\n');
