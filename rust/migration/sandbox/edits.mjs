// Edits of the recorded chapters with the native engine, through the layout
// worker of the Sandbox: an edited chapter has to be the one that a new engine
// gives. Also what the worker does when builds pile up and when the engine
// stops. Record first (run.mjs). See README.md.
//   node edits.mjs [EDITION…] [--wasm FILE] [--require-native]
//   node edits.mjs [EDITION…] --installed /path/to/node_modules/postext [--replay]
import {spawn} from 'node:child_process';
import {existsSync,readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {join,matchesGlob,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {parseArgs} from 'node:util';
import {here,stampOf,work,writeModules} from './modules.mjs';
import {recordedFace,verifyRecording} from './replay.mjs';
import {select} from './coverage.mjs';
const {values:ask,positionals}=parseArgs({allowPositionals:true,options:{replay:{type:'boolean'},installed:{type:'string'},wasm:{type:'string'},one:{type:'string'},'require-native':{type:'boolean'}}});
if(ask.installed&&ask.wasm)throw new Error('the installed package already includes its engine');
const wasm=resolve(ask.wasm??process.env.POSTEXT_SESSION_WASM??join(work,'session.wasm'));
const recorded=n=>join(work,'cases',n,'cases.json.gz');

if(!ask.one){
  writeModules();
  const {editions}=await import('./books.mjs');
  const names=select(editions(),positionals),stamp=stampOf();
  if(!names.length)throw new Error('no editions');
  if(ask.replay)await verifyRecording(work,names);
  else for(const name of names){
    if(!existsSync(recorded(name))||JSON.parse(readFileSync(join(work,'cases',name,'info.json'))).stamp!==stamp)
      throw new Error(`${name}: missing or stale recording, run run.mjs --only-record`);
  }
  let failed=0,skipped=0;
  for(const n of names){
    const code=await new Promise((done,reject)=>spawn(process.execPath,['--max-old-space-size=8000',fileURLToPath(import.meta.url),'--one',n,...(ask.installed?['--installed',resolve(ask.installed)]:['--wasm',wasm])],{stdio:'inherit'}).on('error',reject).on('close',done));
    if(code===77)skipped++;
    else if(code!==0){failed++;console.error(`${n}: child ${code===null?'terminated':'exited with '+code}`);}
  }
  const passed=names.length-failed-skipped;
  console.log(`${names.length} editions, ${passed} edited natively, ${skipped} expected fallbacks, ${failed} failed`);
  process.exit(!passed||failed||((ask.installed||ask['require-native'])&&skipped)?1:0);
}

const {handle:reference,load}=await import('./host.mjs');
const packed=ask.installed?await (await import('./installed.mjs')).installed(ask.installed):null;
const handle=packed?.handle??reference;
const {linesOf}=await import('./document.mjs');

const {configFontUses,collectFontPayloadsForFamilies}=await load('postext-sandbox','controls/fonts/fontLoader');
const c=JSON.parse(gunzipSync(readFileSync(recorded(ask.one)))),name=ask.one;
const buffer=file=>{const b=readFileSync(file);return b.buffer.slice(b.byteOffset,b.byteOffset+b.length);};
await handle.registerFonts(c.faces.map(({file,before,...f})=>({...f,buffer:recordedFace(work,file)})));
// The recording has the faces used in the original language. Like
// LayoutService, also send custom families that a later edit needs (for
// instance the French lettering of a Japanese comic). Only use this book's
// own files. Missing files must still surface as a refusal.
const sent=new Set(c.faces.map(f=>f.family));
let opened=false;
async function ensureEditedFonts({config,content}){
  if(!config.customFonts?.some(f=>!sent.has(f.name)))return;
  const uses=configFontUses(config,content.markdown);
  const needed=config.customFonts.map(f=>f.name).filter(f=>!sent.has(f)&&uses.has(f));
  if(needed.length===0)return;
  if(!opened){const {open}=await import('./books.mjs');await open(name);opened=true;}
  const payloads=await collectFontPayloadsForFamilies(needed);
  if(payloads.length)await handle.registerFonts(payloads);
  for(const p of payloads)sent.add(p.family);
}
const module=packed?null:buffer(wasm),fresh=packed?.fresh??(async()=>{const r=await handle.useEngine('native',{sessionWasm:module});if(r.engine!=='native')throw new Error(r.reason);});
await fresh();

// How many documents the engine composes, and a stop when one is asked.
let composed=0,stops=0;
if(!packed){
const {NativeLayout}=await load('postext','vdt/nativeLayout');
const compose=NativeLayout.prototype.build;
NativeLayout.prototype.build=function(...args){composed++;if(stops>0){stops--;throw new WebAssembly.RuntimeError('unreachable');}return compose.apply(this,args);};
const errors=console.error;console.error=(...a)=>{if(!String(a[0]).includes('native engine stopped'))errors(...a);};
}

let wrong=0;
const check=(what,right,seen)=>{if(!right){wrong++;console.log(`  ${name}: ${what}${seen===undefined?'':`: ${seen}`}`);}};
const build=async(state,options={})=>{let stats;const at=performance.now();
  const doc=await handle.build(state.content,state.config,{...options,onStats:s=>{stats=s;}});return {doc,stats,ms:performance.now()-at};};
const text=doc=>linesOf('',doc,new Set(),null);
const place=(a,b)=>{let i=0;while(i<a.length&&a[i]===b[i])i++;return `${a.slice(Math.max(0,i-60),i+60)} | ${b.slice(Math.max(0,i-60),i+60)}`;};

const own=c.builds.map((b,i)=>({b,i})).filter(({b})=>b.rounds.includes('paginate')&&b.chapter!==null);
const longest=own.toSorted((x,y)=>y.b.content.markdown.length-x.b.content.markdown.length)[0];
if(!longest)throw new Error(`${name}: no chapter to edit`);
const stateOf=b=>({content:{...b.content,resources:c.resources[b.resources]},config:c.configs[b.config]});
const start=stateOf(longest.b),other=own.find(({b})=>b.chapter!==longest.b.chapter);
// A paragraph in the middle, outside every directive and table.
const paragraphs=[...start.content.markdown.matchAll(/(?<=\n\n)\p{L}[^\n]{40,}(?=\n\n)/gu)];
const middle=paragraphs[Math.floor(paragraphs.length/2)];
const written=(s,f)=>({...s,content:{...s.content,markdown:f(s.content.markdown)}});
const at=middle?middle.index+Array.from(middle[0]).slice(0,12).join('').length:0;
const insert=words=>s=>written(s,t=>t.slice(0,at)+words+t.slice(at));
const steps=[['open',s=>s]];
if(middle)steps.push(
  ['a letter',insert('a')],
  ['a letter less',s=>written(s,t=>t.slice(0,at)+t.slice(at+1))],
  ['a sentence',insert(' and some more words that make the paragraph longer by a line or two, as a sentence does')],
  ['two paragraphs',s=>written(s,t=>t.slice(0,middle.index)+'A new paragraph.\n\nAnd **another** one, with some more words in it.\n\n'+t.slice(middle.index))],
  ['a heading',s=>written(s,t=>t.slice(0,middle.index)+'## A new heading\n\n'+t.slice(middle.index))],
  ['a paragraph less',s=>written(s,t=>t.replace('A new paragraph.\n\n',''))]);
steps.push(['the end',s=>written(s,t=>t+'\n\nThe last words of the chapter.\n')]);
const body=start.config.bodyText??{},size=body.fontSize??{value:8,unit:'pt'};
steps.push(['the size of the text',s=>({...s,config:{...s.config,bodyText:{...body,fontSize:{...size,value:size.value*1.05}}}})]);
steps.push(['the language of the hyphens',s=>({...s,config:{...s.config,locale:s.config.locale==='fr'?'es':'fr'}})]);
steps.push(['the first settings',s=>({...s,config:start.config})]);
const used=(start.content.resources??[]).find(r=>r.id&&start.content.markdown.includes(r.id));
if(used)steps.push(['a caption',s=>({...s,content:{...s.content,resources:s.content.resources.map(r=>r===used?{...r,caption:'Another caption, of some words more than it had.'}:r)}})]);
if(start.content.continuation?.pageIndex!==undefined)steps.push(['two pages more before it',s=>({...s,content:{...s.content,continuation:{...s.content.continuation,pageIndex:s.content.continuation.pageIndex+2}}})]);
if(start.content.continuation?.headings)steps.push(['a chapter more before it',s=>({...s,content:{...s.content,continuation:{...s.content.continuation,headings:{...s.content.continuation.headings,h1:(s.content.continuation.headings.h1??0)+1}}}})]);
steps.push(['all undone',()=>start]);

let state=start;const states=[],times=[];
for(const [what,change] of steps){
  const next=change(state);
  if(what!=='open'&&next.content.markdown===state.content.markdown&&next.config===state.config&&next.content.resources===state.content.resources&&next.content.continuation===state.content.continuation)
    throw new Error(`${name}: ${what} changed nothing`);
  state=next;
  if(what!=='open')await ensureEditedFonts(state);
  const {doc,stats,ms}=await build(state,{tapesKey:'edited'});
  if(stats.engine!=='native'){
    const known=JSON.parse(readFileSync(join(here,'known.json'))).fallbacks;
    if(!packed&&what==='open'&&known.some(f=>matchesGlob(longest.b.key,f.builds.replace(/\*$/,'**'))&&new RegExp(f.reason).test(stats.engineReason))){
      console.log(`${name}: SKIPPED (${stats.engineReason})`);process.exit(77);
    }
    throw new Error(`${name}: ${what} was not native (${stats.engineReason})`);
  }
  if(name.startsWith('made-scores.')&&(what==='open'||what==='all undone')){
    const scores=doc.blocks.filter(b=>b.type==='score');
    const ink=b=>b.lines.some(l=>l.segments?.some(s=>s.kind==='score'&&s.scoreSystem?.heightPx>0&&s.scoreSystem.svg.includes('<svg')));
    check(`${what}: expected an engraved score, got a placeholder`,scores.length>0&&scores.every(ink));
  }
  states.push([what,state,text(doc)]);times.push([what,ms,stats.reflow]);
}
if(states.length===steps.length){
  // A background build between two edits leaves the second one an edit.
  if(middle){
    if(other){
      const background=await build(stateOf(other.b));
      check('background build fell back',background.stats.engine==='native',background.stats.engineReason);
    }
    const {stats,doc}=await build(insert('b')(state),{tapesKey:'edited'});
    check('edit after a background build fell back',stats.engine==='native',stats.engineReason);
    check('a chapter in the background undoes the edits',['paragraph','region'].includes(stats.reflow)||times[1][2]===stats.reflow,stats.reflow);
    states.push(['an edit after another chapter',insert('b')(state),text(doc)]);
    // Builds that others take the place of: the first may have begun.
    composed=0;let last;
    const all=Array.from({length:6},(_,i)=>{last?.abort();last=new AbortController();return build(insert('c'.repeat(i+1))(state),{tapesKey:'edited',signal:last.signal}).catch(e=>e);});
    const ends=await Promise.all(all);
    if(!packed)check('superseded builds are composed',composed<=2,composed);
    check('the last of them does not come',ends.at(-1).stats?.engine==='native'&&ends.at(-1).doc!==undefined&&ends.slice(0,-1).every(e=>e.doc===undefined));
  }
  for(const [what,s,edited] of states){await fresh();const {doc,stats}=await build(s),clean=text(doc);
    check(`${what}: clean build fell back`,stats.engine==='native',stats.engineReason);
    check(`${what}: the edited chapter is not the one laid out anew`,edited===clean,edited===clean?'':place(edited,clean));}
  if(packed){
    await packed.finish();
    const ms=times.slice(1,middle?4:1).map(t=>t[1]);
    console.log(`${name}: ${states.length} installed states of ${longest.b.pages} pages, ${wrong?`${wrong} WRONG`:'right'}, open ${Math.round(times[0][1])} ms, typing ${ms.length?Math.round(ms.reduce((a,b)=>a+b)/ms.length):'-'} ms`);
    process.exit(wrong?1:0);
  }
  // The engine stops: it starts again, and lays the same out.
  const [,,whole]=states[0];
  await build(start,{tapesKey:'edited'});stops=1;
  const again=await build(start,{tapesKey:'edited'});
  check('it does not start again',again.stats.engine==='native'&&text(again.doc)===whole,again.stats.engineReason);
  // It stops with the first document that it gets: 1.x lays that one out and
  // says why, also from what it keeps.
  await fresh();stops=1;const keep={cacheKey:'stopped'};
  const [one,two]=[await build(start,keep),await build(start,keep)];
  check('no reason of the stop',one.stats.engine!=='native'&&/stopped/.test(one.stats.engineReason??''),one.stats.engineReason);
  check('the reason is lost in the cache',two.stats.cached===true&&two.stats.engineReason===one.stats.engineReason,two.stats.engineReason);
  if(other){const after=await build(stateOf(other.b));check('the next chapter is not for the engine',after.stats.engine==='native',after.stats.engineReason);}
  // The same edits in 1.x, for the time only.
  await handle.useEngine('typescript');const old=[];
  for(const [,s] of states.slice(0,steps.length))old.push((await build(s,{tapesKey:'1.x'})).ms);
  const typing=times.map(([,ms],i)=>[ms,old[i]]).slice(1,middle?4:1),mean=k=>typing.length?Math.round(typing.reduce((n,t)=>n+t[k],0)/typing.length):'-';
  console.log(`${name}: ${states.length} states of ${longest.b.pages} pages, ${wrong?`${wrong} WRONG`:'right'}; open ${Math.round(times[0][1])} ms (1.x ${Math.round(old[0])}), typing ${mean(0)} ms (1.x ${mean(1)}), ${times.slice(1,4).map(t=>t[2]??'new').join('/')}; peak ${Math.round(process.resourceUsage().maxRSS/1024)} MB`);
}
process.exit(wrong?1:0);
