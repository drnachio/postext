// Observe the raw 1.x requests on fully styled sheets. The hook changes
// this test process's view of exactly one compiled module. The recorder
// is disabled for all timing samples and plain result comparisons.
import {strict as assert} from 'node:assert';
import {registerHooks} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import {readFileSync,realpathSync} from 'node:fs';

const root=process.env.POSTEXT_LETTER_DIST;
const file=pathToFileURL(realpathSync(join(root,'comics/lettering/letter.js'))).href;
const signature='export function letterPanelDetailed(panel, items, env = {}) {';
let seen=0;
const hook=registerHooks({load(url,ctx,next){
  const r=next(url,ctx);
  if(url!==file)return r;
  const src=Buffer.from(r.source).toString();
  assert.equal(src.split(signature).length,2);
  seen++;
  return {...r,source:src.replace(signature,signature+'observe?.(panel,items,env);')
    +'\nlet observe;export function tap(fn){observe=fn};export {lettered};'};
}});
const {p,capture}=await import('./capture.mjs');
const {read,missing,manifest}=await import('./faces.mjs');
const {plates,host}=await import('./art.mjs');
const {lettered,tap}=await read('comics/lettering/letter');
const {layoutComicPage,comicPageLayoutWarnings}=await read('comics/layoutPage');
const {layoutComicSpread}=await read('comics/spread');
const {layoutComicStrip}=await read('comics/strip');
hook.deregister();
assert.equal(seen,1);

function papers(v) {
  const page={width:v.trimBox.width+2*v.trimBox.x,height:v.trimBox.height+2*v.trimBox.y,index:v.index};
  const left={page,trimBox:v.trimBox,contentBox:v.contentBox,bleedBox:v.bleedBox,mirrorMargins:true};
  const shift=(r,dx,dy)=>({...r,x:r.x+dx,y:r.y+dy});
  const right={page:{...page,index:v.index+1,width:page.width+14.5},mirrorMargins:false,
    trimBox:shift(v.trimBox,7.25,2.25),contentBox:shift(v.contentBox,3.75,1.25),bleedBox:shift(v.bleedBox,7.25,2.25)};
  return {left,right};
}

const scripts=text=>p.parseMarkdown(text).flatMap(b=>b.comic?[b.comic]:[]);
const smoke=process.argv.includes('--smoke');
const edits=process.argv.includes('--edits');
function* entries(){
  for(const {text,key,views,settings,resources}of plates(p)){
    const all=scripts(text);
    for(const [ordinal,s]of all.entries()){
      for(const [side,v]of views.entries()){
        const suite=key.startsWith('episode/')||key.endsWith('/content.en.md');
        if((edits||!smoke)&&(!suite||side||ordinal))continue;
        const spread=p.isComicSpread(s);
        yield {key:[key,ordinal,side].join('/'),text,ordinal,settings,resources,v,spread,strip:s.kind==='strip'};
      }
    }
  }
}

function illustrated(row){
  const {text,ordinal,v,spread,strip,settings,resources}=row;
  const s=scripts(text)[ordinal];
  const resolved=host(p,settings,v);
  const files=new Map(resources.map(r=>[r.id,r]));
  const params={resolved,resources:files,sourceOffset:v.sourceOffset};
  if(strip){
    const width=p.comicStripWidth(p.comicStripPlacement(s.attrs),v.contentBox.width,v.dpi);
    const height=p.comicStripExtent(s,width,v.dpi,false,v.contentBox.height);
    return ()=>[layoutComicStrip(s,{...params,pageIndex:v.index,width,height,x:v.contentBox.x,y:v.contentBox.y})];
  }
  if(spread){
    const pair=papers(v);
    return ()=>layoutComicSpread(s,{...params,...pair});
  }
  return ()=>[layoutComicPage(s,{...params,page:{index:v.index},trimBox:v.trimBox,bleedBox:v.bleedBox,
    contentBox:v.contentBox,mirrorMargins:v.mirrorMargins})];
}

function project(pages){
  return pages.map(comic=>({comic,warnings:comicPageLayoutWarnings(comic)}));
}
function casesForRun(){
  const all=[...entries()];
  if(process.argv.includes('--axes')){
    const plate=all.find(p=>p.key==='case/vertical/0/0');
    assert(plate);
    return manifest.filter(f=>f.weight===400&&!f.italic).map(({family})=>({
      ...plate,key:'axis/'+family,
      text:':::page\n::panel\nA{vertical}: 中\n:::',
      settings:{...plate.settings,comics:{lettering:{fontFamily:family}}}
    }));
  }
  if(process.argv.includes('--examples')){
    return all.filter(q=>q.key.startsWith('case/')||q.key.startsWith('drawing/')
      ||q.key==='episode/en/0/0'||q.key==='comic-double-spread/content.en.md/0/0');
  }
  return all;
}

// Start from the exact authored script used in the original timed
// suite. Edit one visible source unit immediately before the newline.
// The most crowded panel is chosen by item count in script order.
function changed(row){
  const before=illustrated(row);
  let picked;
  tap((_,items)=>{
    if(!picked||items.length>picked.length)picked=items;
  });
  lettered.clear();
  before();
  tap(null);
  const target=picked[0],at=target.sourceMap.at(-1)+1-row.v.sourceOffset;
  assert.equal(row.text[at],'\n',row.key);
  return {...row,change:{at,insert:'!',target:target.id}};
}

function snapshot(call){
  const requests=[];
  lettered.clear();
  tap((panel,items,env)=>requests.push({panel,items,env}));
  const pages=project(call());
  tap(null);
  return {requests,pages};
}

function edit(row,time){
  const {text,ordinal,change:{at,insert,target}}=row;
  const splice=()=>text.slice(0,at)+insert+text.slice(at);
  const edited={...row,text:splice()};
  const parse=time('source',()=>scripts(splice())[ordinal]);
  assert.deepEqual(parse,scripts(edited.text)[ordinal]);
  const from=illustrated(row),to=illustrated(edited);
  const original=snapshot(from);
  const baseline=[...lettered];
  const result=snapshot(to);
  const field=r=>r.requests.flatMap(q=>q.items).find(i=>i.id===target).text.map(t=>t.text).join('');
  assert.equal(field(result),field(original)+insert,row.key);
  // Undo must be a hit on the original entries. For the edit restore
  // only the previous sheet outside each timing interval, so a warmup
  // can never turn a miss into a retained result.
  const next=time('edit',to,()=>{
    lettered.clear();
    for(const [k,v]of baseline)lettered.set(k,v);
  });
  assert.deepEqual(project(next),result.pages,row.key);
  const undo=time('undo',from,to);
  assert.deepEqual(project(undo),original.pages,row.key);
  const bytes=time('encode',()=>JSON.stringify(result.pages));
  assert.deepEqual(JSON.parse(bytes),JSON.parse(JSON.stringify(result.pages)));
  return {...result,original};
}

const cases=edits?casesForRun().map(changed):casesForRun();
let count=0;
capture('illustrated',cases,(_,row,time)=>{
  if(edits){
    const result=edit(row,time);
    console.log(++count,row.key);
    return result;
  }
  const call=illustrated(row);
  const requests=[];
  lettered.clear();
  tap((panel,items,env)=>requests.push({panel,items,env}));
  const pages=project(call());
  tap(null);
  const fresh=time('fresh',()=>{lettered.clear();return call()});
  const cached=time('cached',call);
  assert.deepEqual(project(fresh),pages,row.key);
  assert.deepEqual(project(cached),pages,row.key);
  if(!(++count%10)||!smoke)console.log(count,row.key);
  return {requests,pages};
});
assert.deepEqual([...missing],[]);
