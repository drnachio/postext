import {createHash} from 'node:crypto';
import {createReadStream,readFileSync} from 'node:fs';
import {createGunzip} from 'node:zlib';
import {join} from 'node:path';

async function serial(names,job){
  for(const name of names)await job(name);
}

// A package comparison must be able to replay a fixed corpus even while
// work on the next engine changes the source stamp. Never rewrite a
// reference or silently keep only the editions still on disk in this mode.
export async function verifyRecording(work,names,each=serial){
  if(!names.length)throw new Error('no editions');
  const versions=new Set();
  await each(names,async n=>{
    const dir=join(work,'cases',n),info=JSON.parse(readFileSync(join(dir,'info.json')));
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

/** A recorded face is named by the digest of the bytes the worker received. */
export function recordedFace(work,file){
  if(!/^[a-f0-9]{24}$/.test(file))throw new Error('invalid recorded font name');
  const bytes=readFileSync(join(work,'cases/fonts',file));
  if(createHash('sha256').update(bytes).digest('hex').slice(0,24)!==file)
    throw new Error(`changed recorded font: ${file}`);
  return bytes.buffer.slice(bytes.byteOffset,bytes.byteOffset+bytes.length);
}
