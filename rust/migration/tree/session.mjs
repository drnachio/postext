// Time and size of the document tree that a session writes, and the HTML
// that `postext` makes of it.
//   POSTEXT_LETTER_DIST=… node session.mjs SESSION.wasm|ADDON.node [PAGES]
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const require=createRequire(import.meta.url);
const dist=name=>import(pathToFileURL(join(process.env.POSTEXT_LETTER_DIST,name)));
const {SessionLibrary}=await dist('session/index.js');
const {nativeDocument,renderToHtml}=await dist('index.js');
const fonts=await dist('shaping/index.js');
await fonts.measureWithFontFiles();
const [file,n='100']=process.argv.slice(2);
const api=file.endsWith('.node')?require(resolve(file)):(await WebAssembly.instantiate(readFileSync(file))).instance.exports;
const session=new SessionLibrary(api).session();
// The HTML renderer asks for the box of a font, and the session for its outlines.
const face=(name,family,weight,italic)=>{
  const bytes=readFileSync(new URL('../../../packages/postext-cli/fonts/'+name,import.meta.url));
  session.registerFont(bytes,{family,weight,italic});
  fonts.noteMeasuredFace(family,weight,italic?'italic':'normal',bytes);
};
face('EBGaramond-400.ttf','EB Garamond',400,false);face('EBGaramond-700.ttf','EB Garamond',700,false);face('EBGaramond-400i.ttf','EB Garamond',400,true);
face('OpenSans-400.ttf','Open Sans',400,false);face('OpenSans-600.ttf','Open Sans',600,false);face('OpenSans-700.ttf','Open Sans',700,false);
const words='The bees leave the hive early and fly over the wide garden while the *gardener* counts them **one by one** until noon. '.repeat(5);
const text=Array.from({length:+n},(_,i)=>`## Section ${i+1}\n\n${words}\n\n${words}\n\n- One row\n- Another row`).join('\n\n');
const config={layout:{layoutType:'double'},bodyText:{fontFamily:'EB Garamond'}};
const times={};
function time(name,run){let best=Infinity,out;for(let i=0;i<5;i++){const t=performance.now();out=run();best=Math.min(best,performance.now()-t);}times[name]=+best.toFixed(2);return out;}
session.open(text,{config});
const summary=session.compose();
const bytes=time('tree',()=>session.request('documentTree'));
time('page',()=>session.request('pageTree',{page:summary.pages>>1}));
const tree=time('decode',()=>nativeDocument(bytes,config));
assert.equal(tree.pages.length,summary.pages);
const html=time('html',()=>renderToHtml(tree));
assert(html.includes('gardener'));
console.log(JSON.stringify({pages:summary.pages,bytes:bytes.length,html:html.length,ms:times}));
session.close();
