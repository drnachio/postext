// The existing viewer test dependency drives a fresh, empty headless
// browser. Load the session package from disk without a server or network.
import {createRequire} from 'node:module';
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-viewer/package.json',import.meta.url));
const puppeteer=await import(pathToFileURL(require.resolve('puppeteer-core')).href);

/** Run `use` on an empty page of a new browser. `answer` gives the reply to
 *  other paths of its origin, and nothing leaves for the network. */
export async function onPage(use,{answer}={}) {
  const executablePath=process.env.CHROME??(process.platform==='darwin'?'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome':
    process.platform==='win32'?'C:/Program Files/Google/Chrome/Application/chrome.exe':'/usr/bin/google-chrome');
  const browser=await puppeteer.default.launch({executablePath,headless:true});
  try {
    const page=await browser.newPage();
    page.on('pageerror',err=>console.error('session browser error',err.message));
    // A module worker needs an origin shared with its owner. Intercept
    // every request before navigating. No HTTP request leaves this test.
    const origin='https://postext.test/';
    await page.setRequestInterception(true);
    page.on('request',req=>{
      const own=answer&&req.url().startsWith(origin)?answer(new URL(req.url()).pathname):null;
      if(own) void req.respond({status:200,...own});
      else if(req.url()===origin) void req.respond({status:200,contentType:'text/html',body:'<!doctype html><meta charset="utf-8"><link rel="icon" href="data:,">'});
      else void req.abort();
    });
    await page.goto(origin);
    return await use(page);
  } finally {await browser.close();}
}

// The distributed session/index.js can import sibling chunks. Keep its
// directory on the test origin so the page and worker resolve the same
// relative imports, even when the chunk names change between builds.
function sessionModules(entry) {
  const dist=new URL('../',entry);
  return {answer(path){
    if(!/^\/(?:[\w-]+\/)*[\w.-]+\.js$/.test(path))return null;
    const file=path==='/session/index.js'?entry:new URL(path.slice(1),dist);
    try {return {contentType:'text/javascript',body:readFileSync(file)};}
    catch(e){if(e.code==='ENOENT')return null;throw e;}
  }};
}

export async function inBrowser(suite,wasm,entry) {
  const fixture=readFileSync(new URL('./session-cases.mjs',import.meta.url),'utf8');
  return onPage(page=>
    // Keep every authored own key on the trip into the page. A JavaScript
    // object literal treats "__proto__" specially, unlike the JSON input.
    page.evaluate(async({fixture,wasm,encoded})=>{
      const suite=JSON.parse(encoded);
      const moduleUrl=text=>URL.createObjectURL(new Blob([text],{type:'text/javascript'}));
      const api=new URL('/session/index.js',location.href).href;
      const runner=moduleUrl(fixture);
      const workerSource=moduleUrl(`
        import {SessionLibrary} from "${api}";
        import {replay} from "${runner}";
        self.onmessageerror=()=>self.postMessage({error:"failed to deserialize module or inputs at the worker"});
        self.onmessage=async({data})=>{
          try{ self.postMessage({results:replay(await SessionLibrary.fromWasm(data.module),data.suite)}) }
          catch(e){ self.postMessage({error:String(e.stack??e)}) }
        };
      `);
      const worker=new Worker(workerSource,{type:'module'});
      let timer;
      try {
        const {SessionLibrary}=await import(api);
        const {replay}=await import(runner);
        const module=await WebAssembly.compile(Uint8Array.from(atob(wasm),c=>c.charCodeAt(0)));
        const response=new Promise((resolve,reject)=>{
          timer=setTimeout(()=>reject(Error("session worker did not reply in 30 s")),30000);
          worker.onmessageerror=()=>reject(Error("invalid worker reply"));
          worker.onerror=e=>reject(Error(e.message||"could not load the session worker"));
          worker.onmessage=({data})=>data.error?reject(Error(data.error)):resolve(data.results);
        });
        worker.postMessage({module,suite});
        const chrome=replay(await SessionLibrary.fromWasm(module),suite);
        return {chrome,worker:await response};
      } finally {
        clearTimeout(timer);
        worker.terminate();
        for (const url of [runner,workerSource]) URL.revokeObjectURL(url);
      }
    },{fixture,wasm:wasm.toString('base64'),encoded:JSON.stringify(suite)}),sessionModules(entry));
}

/** End a module worker in the middle of a composition. The browser lists
 *  its workers, so the thread is known to be gone. */
export async function cancelInBrowser(wasm,entry,font,text,config) {
  const input={wasm:wasm.toString('base64'),font:font.toString('base64'),text,config};
  return onPage(async page=>{
    await page.evaluate(async({wasm,font,text,config})=>{
      const raw=v=>Uint8Array.from(atob(v),c=>c.charCodeAt(0));
      const url=t=>URL.createObjectURL(new Blob([t],{type:'text/javascript'}));
      const api=new URL('/session/index.js',location.href).href;
      const module=await WebAssembly.compile(raw(wasm));
      const {SessionLibrary}=await import(api);
      const open=text=>`const s=(await SessionLibrary.fromWasm(data.module)).session();
        s.registerFont(data.font,{family:"EB Garamond"});s.open(${text},{config:data.config});`;
      const job=url(`import {SessionLibrary} from "${api}";
        self.onmessage=async({data})=>{${open('data.text')}self.postMessage("composing");self.postMessage(s.compose().pages);};`);
      const own=(await SessionLibrary.fromWasm(module)).session();
      own.registerFont(raw(font),{family:'EB Garamond'});
      own.open('One word here.',{config});
      own.compose();
      const worker=new Worker(job,{type:'module'});
      window.job={own,worker,replies:[]};
      await new Promise((done,fail)=>{
        worker.onerror=e=>fail(Error(e.message));
        worker.onmessage=({data})=>{window.job.replies.push(data);done();};
        worker.postMessage({module,font:raw(font),text,config});
      });
    },input);
    const running=page.workers().length;
    const ended=await page.evaluate(async()=>{
      const {own,worker,replies}=window.job;
      await new Promise(done=>setTimeout(done,300));
      own.edit({chapter:0,start:0,end:3,text:'Two'});
      worker.terminate();
      own.edit({chapter:0,start:0,end:3,text:'One'});
      return {replies,text:own.page(0).fragments[0].lines[0].text,revision:own.revision};
    });
    const start=performance.now();
    while(page.workers().length>0){
      if(performance.now()-start>10000)throw Error('the worker did not end in 10 s');
      await new Promise(done=>setTimeout(done,10));
    }
    const ms=Math.round(performance.now()-start);
    if(running!==1||ended.replies.join()!=='composing'||ended.text!=='One word here.'||ended.revision!==2)
      throw Error('cancelled worker: '+JSON.stringify({running,ended}));
    return {endedMs:ms};
  },sessionModules(entry));
}
