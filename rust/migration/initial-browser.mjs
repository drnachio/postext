// Compare every visible character box, including opening punctuation,
// independently of DOM order. Use only the bundled publication fixture.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';

const require=createRequire(new URL('../../packages/postext-viewer/package.json',import.meta.url));
const puppeteer=await import(pathToFileURL(require.resolve('puppeteer-core')).href);
const font=readFileSync(new URL('../../apps/web/public/fonts/Lora-Regular.ttf',import.meta.url)).toString('base64');
const executablePath=process.env.CHROME??(process.platform==='darwin'?'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome':
  process.platform==='win32'?'C:/Program Files/Google/Chrome/Application/chrome.exe':'/usr/bin/google-chrome');
const browser=await puppeteer.default.launch({executablePath,headless:true,timeout:120_000});

try {
  const page=await browser.newPage();
  await page.setRequestInterception(true);
  page.on('request',req=>void req.abort());
  const cases=process.argv.slice(2);
  assert(cases.length>=2,'pass the original and updated output directories');
  for(const scale of [1,2]){
    let original, raster;
    await page.setViewport({width:800,height:640,deviceScaleFactor:scale});
    for(const path of cases){
      const source=readFileSync(join(path,'ua1-book.html'),'utf8');
      assert(!/<script\b/i.test(source));
      await page.setContent(source,{timeout:90_000});
      const result=await page.evaluate(async data=>{
        const bytes=Uint8Array.from(atob(data),c=>c.charCodeAt(0));
        for(const weight of ['400','600','700'])for(const style of ['normal','italic']){
          const face=new FontFace('Lora',bytes,{style,weight});
          document.fonts.add(await face.load());
        }
        await document.fonts.ready;
        const boxes=[];
        const lines=[...document.querySelectorAll('.pt-line')];
        const range=document.createRange();
        for(const [i,line] of lines.entries()){
          const walker=document.createTreeWalker(line,NodeFilter.SHOW_TEXT);
          let text;
          while((text=walker.nextNode())){
            let start=0;
            for(const c of text.data){
              const end=start+c.length;
              if(!/\s/.test(c)){
                range.setStart(text,start);
                range.setEnd(text,end);
                const b=range.getBoundingClientRect();
                boxes.push([i,c,b.x,b.y,b.width,b.height]);
              }
              start=end;
            }
          }
        }
        boxes.sort((a,b)=>a[0]-b[0]||a[2]-b[2]||a[3]-b[3]||a[1].localeCompare(b[1]));
        const reading=lines.map(l=>l.textContent);
        const anchors=[...document.querySelectorAll('a[href="https://example.org/river"]')].map(a=>a.textContent);
        return {boxes,reading,anchors};
      },font);
      const {boxes,reading,anchors}=result;
      assert(boxes.length>800 && reading.length>20);
      const differences=original?boxes.filter((r,i)=>JSON.stringify(r)!==JSON.stringify(original[i])):[];
      const shot=Buffer.from(await page.screenshot({fullPage:true}));
      const maxDelta=differences.length ? Math.max(...boxes.map((r,i)=>{
        const a=original[i];
        assert.deepEqual(a.slice(0,2),r.slice(0,2));
        return Math.max(...r.slice(2).map((v,k)=>Math.abs(a[k+2]-v)));
      })):0;
      console.log(JSON.stringify({scale,lines:reading.length,characters:boxes.length,anchors,
        complete:reading.some(s=>s.startsWith('A small'))&&reading.some(s=>s.startsWith('«Inside')),
        differences:differences.length,maxDelta,samePixels:raster?raster.equals(shot):null}));
      if(original){
        assert.equal(boxes.length,original.length);
        // A DOM Range can round the two pieces of «nside a different
        // way after the letter is inserted. Keep the affected text,
        // coordinates and raster independent in this comparison.
        if(differences.length){
          assert.equal(differences.map(r=>r[1]).join(''),'nside');
          assert(differences.every(r=>r[0]===8));
          assert(maxDelta<=1/64);
        }
        assert(raster.equals(shot),'paint changed');
        assert.deepEqual(anchors,['Riverside']);
        assert(reading.some(s=>s.startsWith('A small'))&&reading.some(s=>s.startsWith('«Inside')));
      }
      original??=boxes;
      raster??=shot;
    }
  }
} finally {
  await browser.close();
}
