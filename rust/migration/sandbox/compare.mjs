// The recorded builds of a book, laid out by the native engine through the
// layout worker of the Sandbox.
//   node compare.mjs EDITION OUT.jsonl.gz WASM MODE [ROUND,…]     (run.mjs calls it)
import {createWriteStream,readFileSync,writeFileSync} from 'node:fs';
import {createGzip,gunzipSync} from 'node:zlib';
import {join} from 'node:path';
import {handle,load} from './host.mjs';
import {linesOf} from './document.mjs';
import {work} from './modules.mjs';
const [,,edition,out,wasm,mode,rounds]=process.argv;
if(mode==='start'){
  if(!(await load('postext','vdt/nativeLayout')).canStart)throw new Error('nativeLayout.ts has changed: --mode start has no place for its switches (modules.mjs)');
  globalThis.AS_START=true;
}
const c=JSON.parse(gunzipSync(readFileSync(join(work,'cases',edition,'cases.json.gz')))),wanted=rounds?.split(',');
const buffer=file=>{const b=readFileSync(file);return b.buffer.slice(b.byteOffset,b.byteOffset+b.length);};
const began=performance.now(),set=await handle.useEngine('native',{sessionWasm:buffer(wasm)});
if(set.engine!=='native')throw new Error(set.reason);
const loadMs=performance.now()-began;
const zip=createGzip({level:1}),file=createWriteStream(out),known=new Set(),builds=[];zip.pipe(file);
const say=async text=>{if(!zip.write(text))await new Promise(done=>zip.once('drain',done));};
let given=0;
for(const [i,b] of c.builds.entries()){
  // The faces that the page had sent before this build.
  const faces=c.faces.filter(f=>f.before<=i).slice(given);given+=faces.length;
  if(faces.length)await handle.registerFonts(faces.map(({file,before,...f})=>({...f,buffer:buffer(join(work,'cases/fonts',file))})));
  if(wanted&&!b.rounds.some(r=>wanted.some(w=>r===w||r.startsWith(w+'-'))))continue;
  const resources=c.resources[b.resources];let stats,doc,error;
  try{doc=await handle.build({...b.content,resources},c.configs[b.config],{resourcesKey:`r${b.resources}`,onStats:s=>{stats=s;}});}catch(e){error=String(e.message??e);}
  const reason=error?`stopped: ${error}`:stats.engine!=='native'?stats.engineReason??'typescript':undefined;
  builds.push({key:b.key,tsMs:b.ms,ms:stats?.totalMs??0,...(reason?{reason}:{})});
  if(reason){await say(JSON.stringify({key:b.key,reason})+'\n');continue;}
  const {id,markdown}=c.chapters[b.chapter]??{};
  await say(linesOf(b.key,doc,known,b.record?{plan:c.plans[id],continuation:b.content.continuation,markdown,config:c.rawConfig,resources}:null));
}
zip.end();await new Promise(done=>file.on('finish',done));
writeFileSync(out.replace(/\.jsonl\.gz$/,'.times.json'),JSON.stringify({edition,loadMs,peakMB:Math.round(process.resourceUsage().maxRSS/1024),builds}));
process.exit(0);
