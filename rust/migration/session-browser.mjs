// The existing viewer test dependency drives a fresh, empty headless
// browser. No server, network, CDNs, ambient fonts or installed JS package
// are used by the session itself.
import {createRequire} from 'node:module';
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-viewer/package.json',import.meta.url));
const puppeteer=await import(pathToFileURL(require.resolve('puppeteer-core')).href);

export async function inBrowser(suite,wasm,entry) {
  const script=readFileSync(entry,'utf8');
  const fixture=readFileSync(new URL('./session-cases.mjs',import.meta.url),'utf8');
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
      if(req.url()===origin) void req.respond({status:200,contentType:'text/html',body:'<!doctype html><meta charset="utf-8"><link rel="icon" href="data:,">'});
      else void req.abort();
    });
    await page.goto(origin);
    // Keep every authored own key on the trip into the page. A JavaScript
    // object literal treats "__proto__" specially, unlike the JSON input.
    return await page.evaluate(async({script,fixture,wasm,encoded})=>{
      const suite=JSON.parse(encoded);
      const moduleUrl=text=>URL.createObjectURL(new Blob([text],{type:'text/javascript'}));
      const api=moduleUrl(script);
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
        for (const url of [api,runner,workerSource]) URL.revokeObjectURL(url);
      }
    },{script,fixture,wasm:wasm.toString('base64'),encoded:JSON.stringify(suite)});
  } finally {await browser.close();}
}
