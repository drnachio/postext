// Differential stress cases for the candidate scan. The only seed is
// the pre-port unit geometry. No winning position is read here.
import {readFileSync} from 'node:fs';
import {capture,replay,selection} from './observe-placement.mjs';

const original=readFileSync(process.argv[3],'utf8').trimEnd().split('\n').map(s=>JSON.parse(s));
const rows=[];
for(const [i,input] of original.entries()){
  const row=structuredClone(input);
  row.key='permute/'+row.key;
  row.panel.direction=row.panel.direction==='rtl'?'ltr':'rtl';
  row.passes=i%4;
  row.units.reverse();
  row.main.reverse();
  row.identityOfTarget.reverse();
  for(const [j,u] of row.units.entries()){
    // Vary the legal alternatives and the active prefix. Equal script
    // priorities distinguish UTF-16 ordering from UTF-8 comparison.
    u.id=['\ue000','\u{10000}','x'][j]+'/'+j;
    u.order=0;
    u.breakBorder=(i+j)%3!==0;
    if((i+j)%3===0)u.variants.reverse();
    row.main[j]=1+(i+j)%u.variants.length;
    if(i%5===0)delete u.pin;
    if(i%7===0)delete u.position;
    if(i%9===0&&!u.position)u.pin={x:row.panel.bbox.x-7,y:row.panel.bbox.y-9};
    // Near ties and negative weighted artwork exercise pruning bounds.
    for(const [k,v] of u.variants.entries())v.cost=(k%3-1)*0.75e-9;
  }
  if(i%2===0)row.panel.softAvoid=[...(row.panel.softAvoid??[]),{...row.panel.bbox,weight:-1.25}];
  rows.push(row);
}
capture('solve',rows,(_,row,time)=>selection(time('search',()=>replay(row))));
