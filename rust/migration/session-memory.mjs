// Memory over a long run of edits: 10,000 of them in four sessions, three
// of which are closed and opened again on the way. It must reach a plateau.
//   node --expose-gc session-memory.mjs SESSION.wasm|ADDON.node [EDITS] [--new-words]
// The words come from a list of 97. With --new-words each is new, and one
// session keeps the widths of 262,144 words at most: give it 1,000,000 edits.
// WebAssembly memory never shrinks, so its length is the most ever used.
// The addon has the memory of the process, after a collection.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {exportsOf,SessionLibrary} from './session-client.mjs';

const [file,count='10000']=process.argv.slice(2).filter(a=>!a.startsWith('--'));
const fresh=process.argv.includes('--new-words');
const edits=+count,wasm=!file.endsWith('.node'),collect=globalThis.gc;
// The process of the addon settles some 20 MiB above where it began, now and
// then after the first half. A session that is never closed adds much more.
const room=32*1048576;
if(!collect)throw Error('run node with --expose-gc');
const api=await exportsOf(file);
const library=new SessionLibrary(api);
const face=readFileSync(new URL('../../packages/postext-cli/fonts/EBGaramond-400.ttf',import.meta.url));
// Two books in two columns, which an edit lays out to the end, and two with
// a page for each section, where it stays in its paragraph.
const config=k=>({layout:{layoutType:k%2?'single':'double'},bodyText:{fontFamily:'EB Garamond'}});
const line='The bees leave the hive early and fly over the wide garden while the gardener counts them one by one until noon. ';
const books=[4,12,30,60].map((n,k)=>Array.from({length:n},(_,i)=>`## Section ${i+1}\n\n${line.repeat(6).trim()}\n\n- One row\n- Another row`).join(k%2?'\n\n:::pagebreak\n\n':'\n\n'));
let opened=0;
function open(k,text=books[k]) {
  const session=library.session();
  session.registerFont(face,{family:'EB Garamond'});
  session.open(text,{config:config(k)});
  session.compose();
  session.treeChanges();
  opened++;
  return {session,text,at:text.indexOf('bees'),word:'bees',extra:0,read:0,k};
}
if(fresh)await words();
/** One session where every edit sets a word that it never had. */
async function words() {
  const {session,text}=open(1,line.trim()),sizes=[];
  let at=text.indexOf('bees'),length=4;
  for(let i=1;i<=edits;i++){
    const word='b'+(i*7919).toString(36);
    session.edit({chapter:0,start:at,end:at+length,text:word});
    length=word.length;
    if(i%(edits/20)===0){collect();sizes.push(wasm?api.memory.buffer.byteLength:process.memoryUsage().rss);}
  }
  session.close();
  console.log(JSON.stringify({backend:wasm?'wasm':'node',edits,newWords:true,mib:sizes.map(n=>+(n/1048576).toFixed(1))}));
  const [half,end]=[Math.max(...sizes.slice(5,10)),Math.max(...sizes.slice(15))];
  assert.ok(end<=(wasm?half:half+room),'the memory of new words has no end');
  process.exit();
}
const live=books.map((_,k)=>open(k));
const samples=[],kinds={};
const start=performance.now();
for(let i=1;i<=edits;i++){
  const one=live[i%live.length],{session}=one;
  // Now and then a paragraph comes or goes, which moves what is after it.
  let done;
  if(i%25===0){
    const start=one.at-4,text=one.extra?'':`Row ${i}.\n\n`;
    done=session.edit({chapter:0,start,end:start+one.extra,text});
    one.extra=text.length;
  }else{
    // The extra paragraph stands before the word.
    const word='b'+(i%97*7919).toString(36)+'x'.repeat(i%97%5);
    const start=one.at+one.extra;
    done=session.edit({chapter:0,start,end:start+one.word.length,text:word});
    one.word=word;
  }
  kinds[done.reflow]=(kinds[done.reflow]??0)+1;
  if(i%10===0)session.page(0,true);
  // The first book is never read again, as by a reader that went away.
  if(i%7===0&&one.k>0){session.treeChanges(one.read);one.read=session.revision;}
  if(i%400===0){session.export('html');session.export('pdf');}
  if(i%250===0){
    const old=(i/250)%live.length;
    if(old>0){live[old].session.close();live[old]=open(old);}
  }
  if(i%(edits/20)===0){
    collect();
    samples.push(wasm?api.memory.buffer.byteLength:process.memoryUsage().rss);
  }
}
const ms=Math.round(performance.now()-start);
live.forEach(one=>one.session.close());
collect();
const mib=n=>+(n/1048576).toFixed(1);
// Half way against the end. The addon shares its process with V8.
const half=Math.max(...samples.slice(5,10)),end=Math.max(...samples.slice(15));
console.log(JSON.stringify({backend:wasm?'wasm':'node',runtime:process.version,edits,sessions:opened,reflow:kinds,ms,
  mib:samples.map(mib),half:mib(half),end:mib(end),heap:mib(api.memory.buffer.byteLength)}));
assert.ok(opened>4&&samples.length===20);
assert.ok(end<=(wasm?half:half+room),`memory grew from ${mib(half)} to ${mib(end)} MiB in the last quarter`);
