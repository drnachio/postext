// The same inputs are constructed in Rust without a host. Paragraphs
// flow continuously. No page or column break forces the observed boundary.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';

const {config,text,cases}=JSON.parse(readFileSync(new URL('./reflow.json',import.meta.url)));
export function* inputs(n,tails=false,settle=false){
  assert.ok(n>=8&&n%4===0);
  const tail=cases.find(c=>c.key==='tail');
  assert.ok(!settle||n>=32);
  const matrix=settle?[{...tail,key:'settle'}]:tails?[
    {...tail,key:'tail-front',page:0},
    tail,
    {...tail,key:'tail-back',page:n-1},
    {...tail,key:'tail-columns',doubleWidth:332,pattern:tail.pattern.concat(tail.pattern)},
  ]:cases;
  for(const {key,sheets,doubleWidth,pattern,page=n/2} of matrix){
    const settings=structuredClone(config);
    if(doubleWidth){
      settings.layout.layoutType='double';
      settings.page.width.value=doubleWidth;
    }
    const a=text.old,b=text.new;
    const unit=pattern.map(k=>text[k]).join('\n\n');
    const groups=Array(n/sheets).fill(unit);
    if(settle)groups[page+11]=unit.slice(0,unit.lastIndexOf('\n\n'));
    const raw=groups.join('\n\n');
    const start=(unit.length+2)*(page/sheets)+unit.indexOf(a);
    assert.equal(raw.slice(start,start+a.length),a);
    const changed=raw.slice(0,start)+b+raw.slice(start+a.length);
    yield {key,config:settings,a,b,start,raw,changed,page,tail:key.startsWith('tail')};
  }
}
export const digest=value=>createHash('sha256').update(JSON.stringify(value)).digest('hex');
export const quantiles=samples=>{
  const sorted=samples.slice().sort((a,b)=>a-b);
  return [50,95,99].map(p=>Number(sorted[Math.ceil(sorted.length*p/100)-1].toFixed(6)));
};
export const units=n=>Math.round(n*1e5);

export function projectHost(doc){
  const rows=[];
  for(const b of doc.blocks)for(const l of b.lines){
    const {x,y,width,height}=l.bbox;
    rows.push([b.pageIndex,b.columnIndex,l.text,l.sourceStart,l.sourceEnd,...[x,y,width,height,l.baseline].map(units)]);
  }
  return rows;
}

export function projectSession(page){
  const rows=[];
  for(const f of page.fragments)for(const l of f.lines){
    rows.push([page.index,f.column,l.text,l.source.start.utf16,l.source.end.utf16,...[...l.bounds,l.baseline].map(units)]);
  }
  return rows;
}
