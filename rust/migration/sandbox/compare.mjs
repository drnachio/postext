// The recorded builds of a book, laid out by the native engine through the
// layout worker of the Sandbox.
//   node compare.mjs EDITION OUT.jsonl.gz TARGET ROUNDS MODE     (run.mjs calls it)
import {recordedFace} from './replay.mjs';
import {createWriteStream,readFileSync,writeFileSync} from 'node:fs';
import {createGzip,gunzipSync} from 'node:zlib';
import {join} from 'node:path';
import {linesOf} from './document.mjs';
import {work} from './modules.mjs';
const [,,edition,out,target,rounds,mode]=process.argv;
const c=JSON.parse(gunzipSync(readFileSync(join(work,'cases',edition,'cases.json.gz')))),wanted=rounds?rounds.split(','):null;
const buffer=file=>{const b=readFileSync(file);return b.buffer.slice(b.byteOffset,b.byteOffset+b.length);};
const reference=mode==='installed'?null:(await import('./host.mjs')).handle;
const began=performance.now();
const packed=mode==='installed'?await (await import('./installed.mjs')).installed(target):null;
const handle=packed?.handle??reference;
if(packed)await packed.fresh();
else{
  const set=await handle.useEngine('native',{sessionWasm:buffer(target)});
  if(set.engine!=='native')throw new Error(set.reason);
}
const loadMs=performance.now()-began;
const zip=createGzip({level:1}),file=createWriteStream(out),known=new Set(),builds=[];zip.pipe(file);
const say=async text=>{if(!zip.write(text))await new Promise(done=>zip.once('drain',done));};
// The recording contains 1.x's parsed continuations. A native host
// supplies the matching native sender's cut and source instead. Keep
// the recorded keys, manuscript, settings and expected trees intact.
const sent=new Map();
function incoming(record){
  const carry=record.continuation;
  if(!carry?.jumps?.length)return record;
  const jumps=carry.jumps.map(({fromChapter,fromFrameId,target,frame})=>{
    const jump=sent.get(fromChapter)?.find(j=>j.fromFrameId===fromFrameId&&j.target===target&&j.frame===frame);
    if(!jump?.native)throw new Error(`no native transfer for ${fromChapter}/${fromFrameId} to ${target}`);
    return {...jump,chapter:jump.chapter??fromChapter,fromChapter};
  });
  return {...record,continuation:{...carry,jumps}};
}
let given=0;
for(const [i,b] of c.builds.entries()){
  // The faces that the page had sent before this build.
  const faces=c.faces.filter(f=>f.before<=i).slice(given);given+=faces.length;
  if(faces.length)await handle.registerFonts(faces.map(({file,before,...f})=>({...f,buffer:recordedFace(work,file)})));
  const selected=!wanted||b.rounds.some(r=>wanted.some(w=>r===w||r.startsWith(w+'-')));
  if(!selected&&!b.content.laterPageIds)continue;
  const resources=c.resources[b.resources];let stats,doc,error,content;
  try{content=incoming(b.content);doc=await handle.build({...content,resources},c.configs[b.config],{resourcesKey:`r${b.resources}`,onStats:s=>{stats=s;}});}catch(e){error=String(e.message??e);}
  const reason=error?`stopped: ${error}`:stats.engine!=='native'?stats.engineReason??'typescript':undefined;
  if(b.content.laterPageIds)sent.set(b.chapter,reason?[]:doc.pendingJumps);
  if(!selected)continue;
  builds.push({key:b.key,tsMs:b.ms,ms:stats?.totalMs??0,...(reason?{reason}:{})});
  if(reason){await say(JSON.stringify({key:b.key,reason})+'\n');continue;}
  const {id,markdown}=c.chapters[b.chapter]??{};
  await say(linesOf(b.key,doc,known,b.record?{plan:c.plans[id],continuation:content.continuation,markdown,config:c.rawConfig,resources}:null));
}
if(packed)await packed.finish();
zip.end();await new Promise(done=>file.on('finish',done));
writeFileSync(out.replace(/\.jsonl\.gz$/,'.times.json'),JSON.stringify({edition,loadMs,peakMB:Math.round(process.resourceUsage().maxRSS/1024),builds}));
process.exit(0);
