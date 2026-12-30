// The Sandbox with the native engine against the Sandbox of today, with the
// builds that it asks for the public books and the made ones. See README.md.
//   pnpm sandbox:engine [EDITION…] [options]
//     EDITION           kokoro.ja, 'postext-guide.*', 'made-*': all of them if none is named
//     --wasm FILE       the session module (or POSTEXT_SESSION_WASM)
//     --installed DIR   replay against the worker and module of an npm installation
//     --rounds A,B      only the builds of these modes: paginate, book, unpaginated, pdf, epub, html, cover
//     --out NAME        name of the report (WORK/out/NAME, `last` without one)
//     --before NAME     compare with that report, and fail only for what became worse
//     --jobs N          books at the same time (2)
//     --record          record 1.x again, also what is up to date
//     --only-record     stop after the recording
//     --replay          use one recorded reference, rejecting missing or modified data
//     --keep            keep the documents of the native engine
//     --check           alter recorded documents, to see that the comparison finds it
import {createHash} from 'node:crypto';
import {createReadStream} from 'node:fs';
import {createGunzip} from 'node:zlib';
import {spawn} from 'node:child_process';
import {existsSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {join,matchesGlob,resolve} from 'node:path';
import {parseArgs} from 'node:util';
import {coverage,select} from './coverage.mjs';
import {here,stampOf,work,writeModules} from './modules.mjs';
const flag={type:'boolean',default:false},text={type:'string'};
const {values:ask,positionals}=parseArgs({allowPositionals:true,options:{wasm:text,installed:text,rounds:text,out:text,before:text,jobs:{...text,default:'2'},record:flag,'only-record':flag,replay:flag,keep:flag,check:flag}});
if(ask.replay&&(ask.record||ask['only-record']))throw new Error('--replay never records a reference');
if(ask.installed&&ask.wasm)throw new Error('the installed package already includes its engine');
if(!Number.isSafeInteger(+ask.jobs)||+ask.jobs<1)throw new Error('--jobs must be a positive integer');
if(ask.before&&resolve(work,'out',ask.before)===resolve(work,'out',ask.out??'last'))throw new Error('choose a different --out for the new report');
const json=file=>JSON.parse(readFileSync(file));
const run=(command,...args)=>new Promise((done,reject)=>{
  const child=spawn(command,args,{cwd:here,stdio:['ignore','pipe','pipe'],env:{...process.env,POSTEXT_SANDBOX_WORK:resolve(work)}});let out='',err='';
  child.stdout.on('data',d=>{out+=d;});child.stderr.on('data',d=>{err+=d;});child.on('error',reject);child.on('close',(code,signal)=>done({code:code??1,out,err:signal??err.trim().split('\n').slice(-4).join(' | ')}));});
const node=(file,...args)=>run(process.execPath,'--max-old-space-size=8000',join(here,file),...args);
const python=(...args)=>run('python3','-B',join(here,'diff.py'),...args);
/** `job` for each item, a few at the same time. */
const each=async(items,job)=>{const left=[...items];await Promise.all(Array.from({length:Math.max(1,+ask.jobs)},async()=>{while(left.length)await job(left.shift());}));};

const stamp=stampOf();  // Before the copy: a source that changes meanwhile is recorded again.
writeModules();
const {editions}=await import('./books.mjs');
const names=select(editions(),positionals);
if(!names.length)throw new Error(`no such edition: ${positionals.join(' ')}`);
const infoOf=n=>join(work,'cases',n,'info.json');
// A package comparison must be able to replay a fixed corpus even while
// work on the next engine changes the source stamp. Never rewrite a
// reference or silently keep only the editions still on disk in this mode.
if(ask.replay){
  const versions=new Set();
  await each(names,async n=>{
    const info=json(infoOf(n)),dir=join(work,'cases',n);
    versions.add(info.stamp);
    const input=createHash('sha256').update(readFileSync(join(dir,'cases.json.gz'))).digest('hex').slice(0,24);
    if(info.edition!==n||!info.stamp||input!==info.inputs)throw new Error(`${n}: missing or changed recorded inputs`);
    const sum=createHash('sha256');
    const source=createReadStream(join(dir,'ref.jsonl.gz')),unzip=createGunzip();
    source.on('error',e=>unzip.destroy(e));
    for await(const bytes of source.pipe(unzip))sum.update(bytes);
    if(sum.digest('hex').slice(0,16)!==info.sha)throw new Error(`${n}: changed 1.x reference`);
  });
  if(versions.size!==1)throw new Error('the selected recordings came from different source revisions');
  console.log(`Replaying ${names.length} editions of ${[...versions][0]}`);
}
const stale=ask.replay?[]:names.filter(n=>ask.record||!existsSync(infoOf(n))||json(infoOf(n)).stamp!==stamp);
let failed=0;
await each(stale,async n=>{
  const before=existsSync(infoOf(n))?json(infoOf(n)):null,{code,err}=await node('record.mjs',n,stamp);
  if(code){failed++;console.log(`${n}: not recorded. ${err}`);return;}
  let info=json(infoOf(n));
  // 1.x has to give the same documents again, or they say nothing.
  if(n.startsWith('made-')){
    const repeat=await node('record.mjs',n,stamp);
    if(repeat.code){failed++;console.log(`${n}: repeat recording failed. ${repeat.err}`);return;}
    const again=json(infoOf(n));if(again.sha!==info.sha){failed++;console.log(`${n}: 1.x gives two results`);}info=again;}
  console.log(`${n}: ${info.builds} builds recorded${before&&before.sha!==info.sha?', other than before':''}`);
});
if(failed)process.exit(1);
if(ask['only-record'])process.exit(0);
if(ask.check){
  const {code,out,err}=await python('--check',resolve(work,'cases','made-notes.en','ref.jsonl.gz'));
  console.log(out.trim(),err);process.exit(code);
}

const target=resolve(process.env.INIT_CWD??'.',ask.installed??ask.wasm??process.env.POSTEXT_SESSION_WASM??join(work,'session.wasm'));
if(!existsSync(target))throw new Error(`missing engine at ${target}: see README.md`);
const folder=resolve(work,'out',ask.out??'last');mkdirSync(folder,{recursive:true});
rmSync(join(folder,'summary.json'),{force:true});
const known=json(join(here,'known.json')),results=new Map();
await each(names,async n=>{
  const file=join(folder,n+'.jsonl.gz'),report=join(folder,n+'.json');rmSync(report,{force:true});
  const laid=await node('compare.mjs',n,file,target,ask.rounds??'',ask.installed?'installed':'source');
  const seen=laid.code?laid:await python(resolve(work,'cases',n,'ref.jsonl.gz'),file,join(here,'known.json'),report);
  if(!ask.keep)rmSync(file,{force:true});
  if(seen.code){failed++;console.log(`${n}: STOPPED ${seen.err}`);return;}
  const rows=json(report),times=json(file.replace('.jsonl.gz','.times.json'));
  coverage(rows,times.builds,n);
  if(!ask.rounds&&rows.length!==json(infoOf(n)).builds)throw new Error(`${n}: expected ${json(infoOf(n)).builds} builds, got ${rows.length}`);
  if(ask.installed&&rows.some(r=>r.reason)){
    failed++;
    console.log(`${n}: the installed worker must handle every selected build natively`);
  }
  results.set(n,{rows,times});
  const count=k=>rows.filter(r=>r.verdict===k).length;
  console.log(`${n}: ${rows.length} builds, ${['equal','listed','fallback','refused','stopped','different'].filter(count).map(k=>`${count(k)} ${k}`).join(', ')}`);
});

const rows=names.flatMap(n=>results.get(n)?.rows??[]),taken=rows.filter(r=>r.bad),good=['equal','listed','fallback'];
if(!rows.length)throw new Error('no builds compared');
const count=(list,key)=>{const by=new Map();for(const x of list)for(const k of key(x))by.set(k,(by.get(k)??0)+1);return [...by].sort((a,b)=>b[1]-a[1]);};
const sum=k=>Math.round(names.flatMap(n=>results.get(n)?.times.builds??[]).filter(b=>!b.reason).reduce((s,b)=>s+b[k],0));
console.log(`\n${rows.length} builds: ${count(rows,r=>[r.verdict]).map(([k,n])=>`${n} ${k}`).join(', ')}`);
console.log(`Of the ${taken.length} that the native engine took, the same: ${['pages','lines','look','tree','warnings','config','blocks','record','members'].map(k=>`${k} ${taken.filter(r=>!r.bad.includes(k)).length}`).join(', ')}`);
console.log(`Composition of these: ${sum('tsMs')} ms in 1.x, ${sum('ms')} ms in the native engine`);
for(const [reason,n] of count(rows.filter(r=>r.reason),r=>[r.reason]).slice(0,12))console.log(`  ${n} not taken: ${reason}`);
for(const [field,n] of count(taken,r=>r.fields.map(f=>f[0])).slice(0,25)){const r=taken.find(r=>r.fields.some(f=>f[0]===field)),[,,a,b]=r.fields.find(f=>f[0]===field);
  console.log(`  ${n} ${field}   ${r.key}: ${a.slice(0,50)} / ${b.slice(0,50)}`);}

// An entry of known.json that nothing needs any more has to leave it.
const used=new Set(rows.flatMap(r=>r.used));
if(!ask.rounds)for(const kind of (ask.installed?['differences']:['differences','fallbacks']))known[kind].forEach((k,i)=>{
  if(!used.has(`${kind}/${i}`)&&rows.some(r=>r.verdict!=='refused'&&matchesGlob(r.key,k.builds.replace(/\*$/,'**')))){failed++;console.log(`known.json: nothing needs ${k.builds} ${k.fields??k.reason}`);}});
let bad=rows.filter(r=>!good.includes(r.verdict)).length;
if(ask.before){
  // Worse: it was good, or it had less aspects that differ.
  const old=coverage(rows,names.flatMap(n=>json(join(work,'out',ask.before,n+'.json'))),ask.before,!!ask.rounds);
  const rank=r=>good.includes(r.verdict)?0:1,worse=[],better=[];
  for(const r of rows){const o=old.get(r.key);
    const lost=o.bad&&r.bad?r.bad.filter(k=>!o.bad.includes(k)):[];
    if(rank(r)>rank(o)||!o.reason&&r.reason||lost.length)worse.push([r,lost]);else if(rank(r)<rank(o))better.push(r);}
  console.log(`\nAgainst ${ask.before}: ${better.length} became good, ${worse.length} became worse`);
  for(const [r,lost] of worse.slice(0,40))console.log(`  ${r.key}: ${r.reason??(lost.join(', ')||r.fields[0]?.[0])}`);
  bad=worse.length;
}
writeFileSync(join(folder,'summary.json'),JSON.stringify({rounds:ask.rounds,failed,verdicts:Object.fromEntries(count(rows,r=>[r.verdict])),taken:taken.length,bad:Object.fromEntries(count(taken,r=>r.bad)),fields:count(taken,r=>r.fields.map(f=>f[0]))},null,1));
console.log(`The report of each build is in ${folder}`);
process.exit(bad||failed?1:0);
