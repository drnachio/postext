// The replays of edits of ADR 361 and 363. 1.x opens every public book and
// writes its chapters as rows, and the Rust engine writes letters, words, new
// and removed blocks and long texts all over each one. Every revision is
// compared with the same text composed from nothing
// (crates/engine/examples/support/letters.rs).
//   export POSTEXT_NAMED_FONTS=DIR POSTEXT_LETTER_DIST=DIST POSTEXT_ENGINE=wasm
//   node edit-replay.mjs rows chapters.jsonl            each chapter alone
//   node edit-replay.mjs rows books.jsonl --books       each book, three chapters or more
//   cargo build --release --no-default-features --features csl -p postext-engine --example comic_dialogue
//   node edit-replay.mjs check chapters.jsonl PROGRAM [--sample N] [--workers 4] [--out FILE]
// `rows` takes `--edits N` for the edits asked of each row (24 for chapters and
// 12 for books), and `--layout` to lay each chapter out in 1.x and compare its
// number of pages. `--sample N` takes N rows at equal steps.
import {strict as assert} from 'node:assert';
import {spawn} from 'node:child_process';
import {createReadStream,createWriteStream,globSync,readFileSync,writeFileSync} from 'node:fs';
import {once} from 'node:events';
import {createInterface} from 'node:readline';
import {fileURLToPath} from 'node:url';

const args=process.argv.slice(2);
const option=(name,otherwise)=>{
  const at=args.indexOf('--'+name);
  return at<0?otherwise:args.splice(at,2)[1];
};
const flag=name=>{
  const at=args.indexOf('--'+name);
  return at>=0&&!!args.splice(at,1);
};
process.env.POSTEXT_RECIPE_FACES='1';

async function rows(target,{books,edits,layout}){
  const {p,load}=await import('./openers/faces.mjs');
  const {openBundleZip,readBundle}=await load('bundle/index');
  if(layout){
    const {createCiteprocEngine,STYLES,LOCALES}=await import('../../packages/postext-citeproc/dist/index.js');
    await p.initMathEngine();
    await p.initMusicEngine();
    p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
  }
  const list=name=>JSON.parse(readFileSync(new URL(name,import.meta.url),'utf8'));
  const known=new Set(list('composed/named-faces.json').faces.map(f=>f.family));
  for(const name of ['public','recipe','comic'])for(const f of list(`openers/${name}-faces.json`))known.add(f.family);
  // A family without a pinned face would be measured with another in each engine.
  const own=v=>Array.isArray(v)?v.map(own):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,x])=>
    [k,k==='fontFamily'&&typeof x==='string'&&!known.has(x.split(',')[0].trim().replace(/["']/g,''))?'EB Garamond':own(x)])):v;
  const root=fileURLToPath(new URL('../../apps/web/public/',import.meta.url));
  // One edition of each book in each language, but the Spanish ones, which
  // repeat the design of the English edition.
  const files=globSync('**/*.postext',{cwd:root}).filter(f=>!f.split('/').includes('es')).sort();
  const out=createWriteStream(target);
  let count=0;
  const write=async row=>{
    count++;
    if(!out.write(JSON.stringify(row)+'\n'))await once(out,'drain');
  };
  for(const file of files){
    const zip=openBundleZip(readFileSync(root+file));
    const book=await readBundle(zip.manifest,zip.readFile);
    const config=own(book.config);
    // readBundle makes these times up. They change nothing on the page.
    const resources=own((book.resources??[]).map(({createdAt,updatedAt,...r})=>r));
    const pages=markdown=>layout?{pages:p.buildDocument({markdown,resources},config).pages.length}:{};
    let texts=book.chapters.map(c=>c.markdown);
    if(!texts.length)continue;
    if(!books){
      for(const [i,markdown] of texts.entries())await write({key:file+'#'+i,markdown,config,resources,inspectEdits:edits,...pages(markdown)});
      continue;
    }
    // A book of one chapter repeats it, so that there are others to keep.
    while(texts.length<3)texts=[...texts,...texts];
    await write({key:file,markdown:texts[0],chapters:texts.slice(1),config,resources,inspectEdits:edits});
  }
  out.end();
  await once(out,'finish');
  console.log(files.length,'archives,',count,'rows');
}

async function check(file,program,{sample,workers,save}){
  const all=[];
  for await(const line of createInterface({input:createReadStream(file)}))if(line)all.push(line);
  const step=Math.max(1,all.length/(sample||all.length));
  const taken=[];
  for(let n=0;Math.floor(n)<all.length;n+=step)taken.push(all[Math.floor(n)]);
  const results=[];
  // One row for each run: a row that stops the program is told by its name.
  const run=line=>new Promise((resolve,reject)=>{
    const child=spawn(program,['--named',process.env.POSTEXT_NAMED_FONTS,'--smoke'],{env:{POSTEXT_RECIPE_FACES:'1'}});
    let text='',error='';
    child.stdout.on('data',b=>text+=b);
    child.stderr.on('data',b=>error=(error+b).slice(-400));
    child.stdin.on('error',()=>{});
    child.on('error',reject);
    child.on('close',status=>resolve(status===0?JSON.parse(text).control:{error}));
    child.stdin.end(line+'\n');
  });
  const work=async()=>{
    for(let line;(line=taken.shift());){
      const {key,pages}=JSON.parse(line);
      results.push({key,expected:pages,...await run(line)});
    }
  };
  await Promise.all(Array.from({length:workers},work));
  if(save)writeFileSync(save,results.map(r=>JSON.stringify(r)+'\n').join(''));
  const counts={},times={},wrong=[],stopped=[],apart=[];
  let edits=0;
  for(const r of results){
    if(!r.edits){stopped.push([r.key,r.error??r.unstable]);continue}
    if(r.expected!==undefined&&r.expected!==r.pages)apart.push([r.key,r.expected,r.pages]);
    for(const [kind,what,how,ms,why,block] of r.edits){
      const name=`${what} in ${kind}`;
      edits++;
      (counts[name]??={})[how]=(counts[name][how]??0)+1;
      (times[name]??=[]).push(ms);
      if(why)wrong.push([r.key,name,how,why.slice(0,300),block]);
    }
  }
  const at=(list,p)=>list[Math.ceil((list.length-1)*p)].toFixed(2);
  for(const [name,list] of Object.entries(times).sort()){
    list.sort((a,b)=>a-b);
    console.log(name.padEnd(22),String(list.length).padStart(5),'p50/p95/p99 ms',at(list,.5),at(list,.95),at(list,.99),JSON.stringify(counts[name]));
  }
  console.log(results.length,'rows,',edits,'edits,',wrong.length,'unlike a clean composition,',stopped.length,'rows without edits');
  for(const row of [...wrong,...stopped].slice(0,12))console.log(JSON.stringify(row));
  if(apart.length)console.log(apart.length,'rows with other pages than in 1.x',JSON.stringify(apart.slice(0,8)));
  if(wrong.length||stopped.length)process.exitCode=1;
}

const mode=args.shift();
if(mode==='rows'){
  const books=flag('books'),layout=flag('layout'),edits=Number(option('edits',books?12:24));
  assert(args.length===1&&!(books&&layout),'rows OUT [--books | --layout] [--edits N]');
  await rows(args[0],{books,edits,layout});
}else{
  const sample=Number(option('sample',0)),workers=Number(option('workers',4)),save=option('out');
  assert(mode==='check'&&args.length===2&&process.env.POSTEXT_NAMED_FONTS,'check ROWS PROGRAM [--sample N] [--workers N] [--out FILE]');
  await check(args[0],args[1],{sample,workers,save});
}
