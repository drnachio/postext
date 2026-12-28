// A call cannot be interrupted, so a long job has a worker of its own, and
// ending the worker cancels it.
//   node --expose-gc session-cancel.mjs SESSION.wasm|ADDON.node [--browser] [--trim|--pools]
// It ends workers in the middle of a composition and checks that no reply
// comes, that the thread ends, that its memory comes back, and that a
// session of this thread works on during and after.
//
// The addon composes long books on several threads, and glibc keeps the empty
// pages that they leave for the next job. With --trim, and the library of
// trim.c, it is asked to give them back, and the memory has to be that of the
// start after each job. With --pools it may stay, but more jobs must not add
// to it.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {Worker,isMainThread,parentPort,workerData} from 'node:worker_threads';
import {fileURLToPath} from 'node:url';
import {exportsOf,entry,SessionLibrary} from './session-client.mjs';

const font=readFileSync(new URL('../../packages/postext-cli/fonts/EBGaramond-400.ttf',import.meta.url));
const config={layout:{layoutType:'double'},bodyText:{fontFamily:'EB Garamond'}};
const line='The bees leave the hive early and fly over the wide garden while the gardener counts them one by one until noon. ';
const book=n=>Array.from({length:n},(_,i)=>`## Section ${i+1}\n\n${line.repeat(8).trim()}\n\n${line.repeat(5).trim()}`).join('\n\n');
const wait=ms=>new Promise(done=>setTimeout(done,ms));

if(!isMainThread){
  const {file,sections}=workerData;
  const session=new SessionLibrary(await exportsOf(file)).session();
  session.registerFont(font,{family:'EB Garamond'});
  session.open(book(sections),{config});
  parentPort.postMessage('composing');
  parentPort.postMessage(session.compose().pages);
}else await main();

async function main() {
  const file=resolve(process.argv[2]),wasm=!file.endsWith('.node');
  const library=new SessionLibrary(await exportsOf(file));
  const own=library.session();
  own.registerFont(font,{family:'EB Garamond'});
  own.open(book(3),{config});
  own.compose();
  const first=process.memoryUsage().rss/1048576;
  const before=own.export('html');
  const at={chapter:0,start:book(3).indexOf('The bees')};
  at.end=at.start+3;
  const swap=()=>{own.edit({...at,text:'Two'});own.edit({...at,text:'The'});};
  const start=sections=>{
    const worker=new Worker(fileURLToPath(import.meta.url),{workerData:{file,sections}});
    const replies=[];
    const composing=new Promise((done,fail)=>{worker.on('error',fail);worker.on('message',m=>{replies.push(m);if(m==='composing')done();});});
    const finished=new Promise(done=>worker.on('message',m=>{if(m!=='composing')done();}));
    return {worker,replies,composing,finished};
  };
  // A book that takes long enough to be stopped in the middle.
  let sections=500,whole,pages;
  for(;;sections*=2){
    const job=start(sections);
    await job.composing;
    const t=performance.now();
    await job.finished;
    whole=performance.now()-t;pages=job.replies[1];
    await job.worker.terminate();
    if(whole>1500)break;
  }
  const pools=process.argv.includes('--pools'),trim=process.argv.includes('--trim'),jobs=pools?16:8;
  const ended=[],rss=[];
  for(let i=0;i<jobs;i++){
    const job=start(sections);
    await job.composing;
    await wait(whole*0.2);
    // Other sessions work while that thread composes.
    swap();
    const t=performance.now();
    const over=job.worker.terminate();
    swap();
    const during=performance.now()-t;
    await over;
    ended.push(Math.round(performance.now()-t));
    assert.deepEqual(job.replies,['composing']);
    assert.equal(job.worker.threadId,-1);
    // An addon cannot be stopped, but it does not hold this thread.
    assert.ok(during<whole/4,`this thread waited ${during} ms`);
    if(wasm)assert.ok(ended.at(-1)<whole/4,`a worker of ${whole} ms ended after ${ended.at(-1)} ms`);
    globalThis.gc();
    await wait(50);
    if(trim){process.kill(process.pid,'SIGUSR2');await wait(200);}
    rss.push(Math.round(process.memoryUsage().rss/1048576));
  }
  assert.equal(own.revision,jobs*4);
  assert.deepEqual(own.export('html'),before);
  // The memory of the cancelled jobs is not kept.
  const [early,late]=[rss.slice(0,jobs/2),rss.slice(jobs/2).sort((a,b)=>a-b)];
  assert.ok((pools?late[jobs/4]:late.at(-1))<=Math.max(...early)*1.1+16,`memory after each job: ${rss} MiB`);
  if(trim)assert.ok(Math.max(...rss)<first*1.5+64,`memory of ${Math.round(first)} MiB before and ${rss} MiB after each job`);
  own.close();
  const report={backend:wasm?'wasm':'node',runtime:process.version,sections,pages,wholeMs:Math.round(whole),startMiB:Math.round(first),endedMs:ended,rssMiB:rss};
  if(process.argv.includes('--browser')){
    const {cancelInBrowser}=await import('./session-browser.mjs');
    report.browser=await cancelInBrowser(readFileSync(file),entry,font,book(sections),config);
  }
  console.log(JSON.stringify(report));
}
