// Run from the repository after building postext. Each capture owns a
// new directory. Neither the published report nor older captures change.
import {strict as assert} from 'node:assert';
import {mkdirSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {quantiles} from '../composed/reflow-inputs.mjs';
import {edges} from './edges.mjs';
import {sources,grids,geometry} from './corpus.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const host=p.activeEngineKind();
assert.equal(host,process.env.POSTEXT_ENGINE);
const count=process.argv.includes('--smoke')?1:101;
const folder=process.argv[2];
mkdirSync(folder);

function time(ms,name,operation) {
  const values=[];
  let last;
  for(let i=-5;i<count;i++){
    const t=performance.now();
    last=operation();
    if(i>=0)values.push(performance.now()-t);
  }
  ms[name]=quantiles(values);
  return last;
}
function save(name,inputs,measure){
  const emit=(label,records)=>writeFileSync(join(folder,name+'-'+label+'.jsonl'),
    records.map(r=>JSON.stringify(r)+'\n').join(''),{flag:'wx'});
  emit('inputs',inputs);
  const records=inputs.map(row=>{
    const ms={};
    const control=measure(row,ms);
    return {key:row.key,host,count,control,ms};
  });
  emit('results',records);
  console.log(host,name,records.length);
  return records;
}

function read({text},ms){
  // Include all Markdown in the first timer, including index mark remapping
  // and code fences. Project the parsed comic blocks outside the timer.
  const blocks=time(ms,'chapter',()=>p.parseMarkdown(text));
  const scripts=blocks.flatMap(b=>b.comic?[b.comic]:[]);
  if(scripts.length)time(ms,'fences',()=>scripts.map(s=>p.parseComicFence(text,s.sourceStart)));
  return scripts;
}

function positions({tree}){
  const result=[];
  function walk(list,path){
    result.push({path,lines:p.comicSplitLines(list)});
    list.items.forEach((v,i)=>{if(v.children)walk(v.children,[...path,i]);});
  }
  walk(tree,[]);
  return result;
}

function changes(split,parsed,ms){
  const move=(path,i)=>[
    p.moveComicSplitLine(split,path,i,43.25),
    p.moveComicSplitLine(split,path,i,-2,99.5),
    p.moveComicSplitLine(split,path,i,58.8,29.4),
    p.mergeComicCells(split,path,i),
  ];
  const altered=[];
  for(const {path,lines} of positions(parsed)) {
    for(let i=0;i<lines.start.length;i++)altered.push(...move(path,i));
    const list=p.comicSplitListAt(parsed.tree,path);
    for(let i=0;i<list.items.length;i++){
      for(const axis of ['rows','columns'])altered.push(p.splitComicCell(split,[...path,i],axis));
    }
  }
  if(parsed.tree.items.length>1)time(ms,'move',()=>p.moveComicSplitLine(split,[],0,43.25));
  return altered;
}

function place(tree,settings){
  const {bleed,...options}=settings;
  return p.comicGeometry({tree,...options,bleed:bleed?()=>bleed:undefined});
}

function project({split,views},ms){
  const parsed=time(ms,'parse',()=>p.parseComicSplit(split));
  const {tree}=parsed;
  const lines=positions(parsed);
  const serialized=p.serializeComicSplit(tree);
  const leaves=p.comicSplitLeaves(tree);
  const edits=changes(split,parsed,ms);
  const layout=time(ms,'geometry',()=>views.map(opts=>place(tree,opts)));
  const hits=layout.map(({cells})=>cells.map(({polygon,bbox:b})=>[
    {x:b.x+b.width/2,y:b.y+b.height/2},
    {x:b.x-0.125,y:b.y+b.height},
    {x:b.x+b.width*0.02,y:b.y+b.height*0.04},
    {x:b.x+b.width*0.98,y:b.y+b.height*0.92},
  ].map(q=>p.pointInPolygon(polygon,q))));
  return {parsed,lines,serialized,leaves,edits,layout,hits};
}

const chapters=save('scripts',process.argv.includes('--edges')?[...edges()]:[...sources()],read);
const unique=new Set(chapters.flatMap(row=>row.control.map(c=>c.split).filter(s=>s!==undefined)));
save('grids',[...grids(unique)].map(record=>({...record,views:geometry})),project);
