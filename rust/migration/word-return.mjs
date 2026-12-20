// Public DOCX reader, conversion and merge before the native reader.
// Persist only observable records, outside the tree, with no fixture changes.
import {readFileSync,readdirSync,writeFileSync,mkdirSync,copyFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL,fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const mod=x=>import(pathToFileURL(require.resolve(x)).href);
const word=await mod('postext/word');
const p=await mod('postext');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const [original,revised,output]=process.argv.slice(2).map(s=>resolve(s));
mkdirSync(output);
const input=dir=>readFileSync(join(dir,'cases.ndjson'),'utf8').trim().split('\n').map(s=>JSON.parse(s));
const items=[];
for(const dir of [original,revised]){
  for(const entry of input(dir))items.push({...entry,file:join(dir,entry.id+'.docx')});
}
for(const pkg of ['postext','postext-sandbox']){
  const dir=fileURLToPath(new URL('../../packages/'+pkg+'/src/word/__fixtures__/',import.meta.url));
  for(const file of readdirSync(dir).filter(f=>f.endsWith('.docx')).sort()){
    items.push({id:pkg+'-'+file.slice(0,-5),file:join(dir,file)});
  }
}
assert.equal(new Set(items.map(item=>item.id)).size,items.length,'Use unique document ids across input directories');
const metadata=[];
const times=[];
for(const {id,file,chapters} of items){
  const bytes=new Uint8Array(readFileSync(file));
  copyFileSync(file,join(output,id+'.docx'));
  const read=()=>word.readDocx(bytes);
  const a=performance.now();
  const doc=read();
  const b=performance.now();
  const convert=(doc,mode)=>word.wordToPostext(doc,{
    template:word.parseTemplate(doc.embeddedTemplate)??word.emptyTemplate(),config:{},
    chapters:mode,existingIds:new Set(),untitledChapter:'Untitled',
  });
  const single=convert(doc,'single');
  const c=performance.now();
  const split=convert(doc,'split');
  const d=performance.now();
  const merge=()=>word.applyDocxEdits(bytes,{chapters});
  const result=chapters?merge():null;
  const e=performance.now();
  const record={id,chapters,title:doc.title,author:doc.author,blocks:doc.blocks.length,
    single:single.chapters,split:split.chapters,pictures:single.pictures.map(r=>({id:r.id,alt:r.alt,path:r.media.path})),tables:single.tables,skipped:single.skippedPictures,headingNotes:single.droppedHeadingNotes,
    result:result?{variant:result.variant,writer:result.writer,design:result.design,
      exportId:result.exportId,chapters:result.chapters,edits:result.edits,comments:result.comments,changed:result.changed}:null};
  metadata.push(record);
  const stat={id,bytes:bytes.length,read:b-a,single:c-b,split:d-c,apply:result?e-d:null};
  if(['marks-semantic','marks-formatted','marks-facsimile','edit-01-marks-formatted','postext-old-lantern','eq-integral-formatted','eq-repeat-semantic','eq-matrix-formatted'].includes(id)){
    stat.samples=[];
    for(let i=0;i<101;i++){
      const t=performance.now(),w=read(),t1=performance.now(),fresh=convert(w,'single'),t2=performance.now();
      const applied=result?merge():null;
      stat.samples.push([t1-t,t2-t1,...(applied?[performance.now()-t2]:[])]);
      assert.deepEqual(fresh.chapters,single.chapters);
      if(applied)assert.deepEqual(applied.chapters,result.chapters);
    }
  }
  times.push(stat);
}
writeFileSync(join(output,'cases.ndjson'),metadata.map(r=>JSON.stringify(r)+'\n').join(''));
console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,times,peakKiB:process.resourceUsage().maxRSS}));
