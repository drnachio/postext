// Independent derived checks. Starting only at 1.x input, original
// text blocks and the recorded OpenType requests, recover all physical
// glyph origins and script-local UTF-16 ranges. No Rust drawing command
// is used to calculate the expected position.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';

const [, ,lines,drawing,direct]=process.argv;
function read(path){
  const rows=readFileSync(path,'utf8').trimEnd().split('\n').map(s=>JSON.parse(s));
  const map=new Map(rows.map(row=>[row.key,row]));
  assert.equal(rows.length,map.size);
  return map;
}
const panels=process.argv.includes('--panels');
const utterances=read(join(lines,'wasm',panels?'lettered-inputs.jsonl':'ranking-inputs.jsonl'));
const blocks=read(join(drawing,'wasm','glyphs-inputs.jsonl'));
const original=read(join(drawing,'wasm','glyphs-results.jsonl'));
const result=read(direct);
const keys=new Set(original.keys());
for(const other of [utterances,blocks,result])assert.deepEqual(new Set(other.keys()),keys);
const segmenter=new Intl.Segmenter(undefined,{granularity:'grapheme'});
const totals={items:keys.size,choices:0,draws:0,glyphs:0,readingGlyphs:0,substitutions:0,missing:0};

function* fragments(block){
  for(const [index,line] of block.lines.entries()){
    const runs=line.runs??[line];
    let last=0;
    const offsets=runs.map(r=>{const x=last;last+=r.text.length;return x});
    assert.equal(runs.map(r=>r.text).join(''),line.text);
    for(const i of line.order??runs.keys())yield {line:index,part:i,text:runs[i].text,offset:offsets[i]};
  }
}

function basesOf(text,choice){
  const ranges=[];
  for(const {start,end} of choice.lines){
    for(let i=start;i<end;){
      const base=i;
      const ruby=text.style[i].ruby;
      i+=text.text.codePointAt(i)>0xffff?2:1;
      if(!ruby)continue;
      if(ruby.group)while(i<end&&text.style[i].ruby?.id===ruby.id)i++;
      ranges.push(text.source.slice(base,i));
    }
  }
  assert.equal(ranges.length,choice.rubies?.length??0);
  return ranges;
}

function sourceMaps(text,choice){
  return choice.lines.map(({start,end},i)=>{
    const map=[];
    let visible='';
    for(let u=start;u<end;u++){
      if(/[\u2066-\u2069]/.test(text.text[u]))continue;
      visible+=text.text[u];
      map.push(text.source[u]);
    }
    assert.equal(visible,choice.block.lines[i].text);
    return map;
  });
}

function positioned(call,base,map,reading){
  const [a,b,c,d,e,f]=call.transform;
  const scale=call.px/call.upem;
  const stretch=Math.abs(a)+Math.abs(b);
  const limits=[...new Set(call.glyphs.map(g=>g.cluster))].sort((x,y)=>x-y);
  limits.push(call.text.length);
  const ends=new Map(limits.map((start,i)=>[start,limits[i+1]]));
  let pen=0;
  return call.glyphs.map((g,i)=>{
    const end=ends.get(g.cluster);
    const from=base+g.cluster, to=base+end;
    assert(to>from);
    const source=reading??map.slice(from,to);
    assert(source.length>0);
    const x=pen+g.xOffset*scale;
    const y=-g.yOffset*scale;
    const next=call.glyphs[i+1];
    let advance=g.xAdvance*scale;
    if(call.tracking&&next?.cluster!==g.cluster){
      advance+=call.tracking*[...segmenter.segment(call.text.slice(g.cluster,end))].length;
    }
    const p=[g.gid,from,to,Math.min(...source),Math.max(...source)+1,
      a*x+c*y+e,b*x+d*y+f,pen*stretch,advance*stretch];
    pen+=advance;
    if(reading)totals.readingGlyphs++;
    if(g.gid===0)totals.missing++;
    totals.glyphs++;
    return p;
  });
}

for(const [key,row] of original){
  const text=utterances.get(key).prepared;
  const actual=result.get(key).control;
  const records=blocks.get(key);
  const shapes=panels?records.control.balloons.map(b=>({block:b.text[0]})):records.control;
  assert.equal(actual.length,shapes.length);
  for(const [i,choice] of shapes.entries()){
    totals.choices++;
    const ranges=panels?[]:basesOf(text,choice);
    let atUnit=0;
    const maps=panels?choice.block.lines.map(line=>{
      const offsets=records.local[i].slice(atUnit,atUnit+line.text.length);
      assert.equal(offsets.length,line.text.length);
      atUnit+=line.text.length+1;
      return offsets;
    }):sourceMaps(text,choice);
    if(panels)assert.equal(atUnit-1,records.local[i].length);
    const expected=[];
    for(const [j,block] of [choice.block,...choice.rubies??[]].entries()){
      const calls=row.control[i][j];
      let at=0;
      for(const run of fragments(block)){
        let used=0;
        if(!run.text&&block.vertical)continue;
        do {
          const call=calls[at++];
          assert(call,key);
          const logical=run.text.slice(used,used+call.text.length);
          assert.equal(logical.length,call.text.length,key);
          if(logical!==call.text){
            assert.equal(logical.replaceAll('！','!').replaceAll('？','?'),call.text,key);
            totals.substitutions++;
          }
          assert(call.text||!run.text);
          const positions=positioned(call,run.offset+used,maps[run.line],ranges[j-1]);
          expected.push({logical,line:run.line,part:run.part,reading:j===0?null:j-1,positions});
          used+=call.text.length;
        }while(used<run.text.length);
      }
      assert.equal(at,calls.length,key);
    }
    const seen=actual[i].placements;
    assert.equal(seen.length,expected.length,key);
    for(const [n,p] of expected.entries())assert.deepEqual(seen[n],p,[key,i,n].join('/'));
    totals.draws+=seen.length;
  }
}
console.log(JSON.stringify(totals));
