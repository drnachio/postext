// The composed pages that the comparisons of `migration/composed` build, as
// one file of cases for `reference.mjs` and `examples/document_tree.rs`.
//   node composed-cases.mjs WORK OUT
import {mkdirSync,readdirSync,readFileSync,writeFileSync} from 'node:fs';
const here=new URL('../composed/',import.meta.url);
const [work,out]=process.argv.slice(2);
mkdirSync(work,{recursive:true});
// The scripts ask 1.x for a layout that is not needed here.
const engine={activeEngineKind:()=>'wasm',buildDocument:()=>({pages:[],blocks:[],contentWarnings:[]})};
const all=new Map(),failed=[];
const say=console.log;
console.log=()=>{};
for(const name of readdirSync(here).filter(f=>f.endsWith('.mjs'))){
  if(!/export (async )?function run|export .*\brun\b/.test(readFileSync(new URL(name,here),'utf8')))continue;
  const add=x=>{if(typeof x?.markdown==='string'&&x.config&&x.markdown.includes('::::page'))all.set(`${name}/${x.key}`,x);};
  const file=n=>`${work}/${name}.${n}`;
  const script=await import(new URL(name,here));
  // A script writes its inputs before it reads the layout.
  try{await script.run(engine,'',file);}catch(e){failed.push(`${name}: ${String(e).slice(0,80)}`);}
  try{for(const x of script.cases?.()??[])add(x);}catch(e){failed.push(`${name}: ${String(e).slice(0,80)}`);}
  let text='';
  try{text=readFileSync(file('inputs.ndjson'),'utf8');}catch{}
  for(const line of text.split('\n').filter(Boolean))add(JSON.parse(line));
}
const cases=[...all].map(([key,x])=>({key,markdown:x.markdown,resources:x.resources??[],config:x.config}));
writeFileSync(out,JSON.stringify({cases}));
say(cases.length,'cases');
for(const f of failed)console.error(f);
