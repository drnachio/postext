// Measure the selectable overlay independently from the glyph paths.
// This probe reads only the publications from fields-book.json.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';

const require=createRequire(new URL('../../packages/postext-viewer/package.json',import.meta.url));
const puppeteer=await import(pathToFileURL(require.resolve('puppeteer-core')).href);
const {unzipSync}=createRequire(new URL('../../packages/postext-scorm/package.json',import.meta.url))('fflate');
const font=readFileSync(new URL('../../apps/web/public/fonts/Lora-Regular.ttf',import.meta.url)).toString('base64');
const executablePath=process.env.CHROME??(process.platform==='darwin'?'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome':
  process.platform==='win32'?'C:/Program Files/Google/Chrome/Application/chrome.exe':'/usr/bin/google-chrome');
const dir=process.argv[2];
const strict=process.argv.includes('--require');
const meta=JSON.parse(readFileSync(dir+'.json','utf8'));
const labels=['12,50','9,75','6,40','5,60','3,00','4,25',null,
  'Acto','El','II','Una','EUR','13,75','kg','2,10','25,00'];
const desired=labels.flatMap((label,n)=>{
  const [page,,,,end]=meta.results[0].positions[n];
  return label?[{label,page,x:22+end*72/300}]:[];
});
assert.equal(desired.length,15);

function sources(kind,epub){
  if(!epub)return [readFileSync(join(dir,'ua1-'+(kind==='fixed'?'book':'flow')+'.html'),'utf8')];
  const files=unzipSync(readFileSync(join(dir,'ua1-'+kind+'.epub')));
  const css=Object.keys(files).filter(k=>k.endsWith('.css')).map(k=>Buffer.from(files[k]).toString()).join('\n');
  return Object.keys(files).sort().filter(k=>/\/(pages|text)\/.*\.xhtml$/.test(k))
    .map(k=>Buffer.from(files[k]).toString().replace(/<link [^>]+>/g,'').replace('</head>',()=>'<style>'+css+'</style></head>'));
}

async function prepare(page,source,width){
  assert(!/<script\b/i.test(source));
  await page.setViewport({width,height:960});
  await page.setContent(source,{timeout:60_000});
  await page.evaluate(async data=>{
    const bytes=Uint8Array.from(atob(data),c=>c.charCodeAt(0));
    for(const style of ['normal','italic'])document.fonts.add(await new FontFace('Lora',bytes,{style}).load());
    await document.fonts.ready;
  },font);
}

async function fixed(page,epub,width){
  const found=[];
  let linked=0;
  for(const [index,source] of sources('fixed',epub).entries()){
    await prepare(page,source,width);
    const result=await page.evaluate(({index,desired})=>{
      const found=[];
      let linked=0;
      for(const [k,sheet] of [...document.querySelectorAll('.sheet,.pt-page')].entries()){
        const rect=sheet.getBoundingClientRect();
        const x=left=>(left-rect.left)*280/rect.width;
        const walker=document.createTreeWalker(sheet.querySelector('.copy')??sheet,NodeFilter.SHOW_TEXT);
        let text;
        while((text=walker.nextNode())){
          if(text.parentElement.closest('[aria-hidden=true]'))continue;
          for(const d of desired){
            if(d.page!==index+k)continue;
            const pos=text.data.indexOf(d.label);
            if(pos<0)continue;
            const range=document.createRange();
            range.setStart(text,pos);
            range.setEnd(text,pos+1);
            const left=range.getBoundingClientRect().left;
            found.push({label:d.label,delta:Math.abs(x(left)-d.x)});
          }
        }
        for(const a of sheet.querySelectorAll('a[href^="https://example.org/"]')){
          const expected=a.href.endsWith('/cafe')?22:desired.find(d=>d.label==='5,60').x;
          // Some fixed writers place the text on an absolutely positioned
          // descendant. Check the clickable ink, not the empty inline parent.
          const selection=document.createRange();
          selection.selectNodeContents(a);
          const target=[...selection.getClientRects()].find(r=>r.width>0);
          if(!target)continue;
          a.querySelector('span')?.scrollIntoView({block:'center',inline:'center'});
          if(!a.querySelector('span'))a.scrollIntoView({block:'center',inline:'center'});
          const hit=[...selection.getClientRects()].find(r=>r.width>0);
          if(!hit)continue;
          const link=document.elementFromPoint(hit.left+hit.width/2,hit.top+hit.height/2)?.closest('a');
          const start=(hit.left-sheet.getBoundingClientRect().left)*280/rect.width;
          if(link===a&&Math.abs(start-expected)<.04)linked++;
        }
      }
      return {found,linked};
    },{index,desired});
    found.push(...result.found);
    linked+=result.linked;
  }
  assert.deepEqual(found.map(r=>r.label).sort(),desired.map(r=>r.label).sort());
  const errors=found.filter(r=>r.delta>.04);
  return {epub,width,matched:found.length-errors.length,linked,
    maxPt:+Math.max(...found.map(r=>r.delta)).toFixed(5),off:errors.map(r=>r.label)};
}

async function flow(page,epub,width){
  const [source]=sources('flow',epub);
  await prepare(page,source,width);
  return page.evaluate(({epub,width})=>{
    const items=[...document.querySelectorAll('.pt-tab-row')];
    const rect=node=>node.getBoundingClientRect();
    const outside=items.filter(row=>[...row.querySelectorAll('.pt-tab-part')].some(c=>
      rect(c).left<rect(row).left-1||rect(c).right>rect(row).right+1||c.scrollWidth>c.clientWidth+1));
    const cast=items.filter(n=>n.querySelector('.pt-tab-end')&&n.querySelector('.pt-tab-rest'));
    const ends=cast.map(n=>rect(n.querySelector('.pt-tab-end')).right);
    const leads=cast.map(n=>rect(n.querySelector('.pt-tab-rest')).left);
    const onColumn=a=>a.length===2&&Math.abs(a[0]-a[1])<.1;
    const borders=items.flatMap(n=>[...n.querySelectorAll('.pt-leader-rule,.pt-leader-dots')])
      .filter(n=>n.getAttribute('aria-hidden')==='true'&&rect(n).width>0&&parseFloat(getComputedStyle(n).borderBottomWidth)>0);
    const rows=items.filter(n=>/^(Fresas|Ciruelas)/.test(n.textContent.trim()));
    const forced=rows.length===2&&rect(rows[0]).bottom<=rect(rows[1]).top+.1;
    return {epub,width,rows:items.length,parts:document.querySelectorAll('.pt-tab-part').length,
      outside:outside.length,overflow:outside.map(n=>n.textContent.trim()),columns:onColumn(ends)&&onColumn(leads),leaders:borders.length,forced,
      links:document.querySelectorAll('a[href^="https://example.org/"]').length};
  },{epub,width});
}

const browser=await puppeteer.default.launch({executablePath,headless:true,timeout:120_000});
try{
  const page=await browser.newPage();
  await page.setRequestInterception(true);
  page.on('request',req=>void req.abort());
  const result={fixed:[],flow:[]};
  for(const epub of [false,true]){
    for(const width of epub?[450]:[320,850])result.fixed.push(await fixed(page,epub,width));
    if(epub||meta.engine==='rust'){
      for(const width of [200,320,720])result.flow.push(await flow(page,epub,width));
    }
  }
  console.log(JSON.stringify(result,null,2));
  if(strict){
    for(const row of result.fixed)assert(row.matched===15&&row.linked===2);
    for(const row of result.flow)assert(row.rows===12&&row.parts===26&&row.outside===0&&
      row.columns&&row.leaders===10&&row.forced&&row.links===2);
  }
}finally{await browser.close();}
