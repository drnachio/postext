// Exercise the installed writers and their importer. A ZIP test alone
// cannot establish whether a file can still carry edits back to Markdown.
import assert from 'node:assert/strict';
import {readFileSync, mkdirSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {createRequire} from 'node:module';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {stories,variants} from './word-cases.mjs';

const require=createRequire(process.env.WORD_CONSUMER || new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),shaping=await load('postext/shaping'),word=await load('postext/word');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const out=resolve(process.argv[2]);
mkdirSync(out);
const write=(name,bytes)=>writeFileSync(join(out,name),bytes,{flag:'wx'});
const facePath=fileURLToPath(new URL('../../apps/web/public/fonts/Lora-Regular.ttf',import.meta.url));
const font=new Uint8Array(readFileSync(facePath));
await p.initMathEngine();
// Give the SVG text fallback the same Lora outlines as the Rust test
// registry. Ordinary prose still uses the original Word font mappings.
const equationFont=process.argv.includes('--equation-font');
const fonts=equationFont?await word.planWordFonts([{family:'serif',weight:400,style:'normal',files:[font]}]):undefined;
if(equationFont)assert.equal(fonts.faces.length,1);
const rasterizeSvg=async(svg,w)=>{
  const {Resvg}=require('@resvg/resvg-js');
  const source={loadSystemFonts:false,fontFiles:[facePath],defaultFontFamily:'Lora',serifFamily:'Lora'};
  return new Uint8Array(new Resvg(svg,{fitTo:{mode:'width',value:w},font:source}).render().asPng());
};
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
for(const family of ['Lora','EB Garamond','Open Sans','Source Code Pro','Courier New','monospace'])
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,font);
const pt=value=>({value,unit:'pt'});
const defaults={locale:'en-us',layout:{layoutType:'single'},
  page:{width:pt(300),height:pt(400),margins:{top:pt(24),bottom:pt(24),left:pt(24),right:pt(24)}}};
const metadata={title:'Samples',author:'R. Solar',date:'2026-12-12T10:00:00Z'};
const records=[],times=[];
const physical=['placement','turns','spans'].find(flag=>process.argv.includes('--'+flag));
const placements=physical?(await import('./placement-stories.mjs'))[physical==='placement'?'placements':physical]:null;
const pipe=process.argv.includes('--pipe');
const rules=process.argv.includes('--rules');
const rich=process.argv.includes('--cells');
const tables=(placements||pipe||rich||rules||process.argv.includes('--tables'))?await import('./word-tables.mjs'):null;
const media=tables??((process.argv.includes('--media')||process.argv.includes('--raster'))?await import('./word-images.mjs'):null);
const equations=process.argv.includes('--equations')?(await import('./word-equations.mjs')).stories:null;
const inputs=equations??placements??(pipe?tables.pipeStories:rules?tables.ruleStories:rich?tables.cellStories:tables?.mediaStoriesForTables??(process.argv.includes('--media')?media.mediaStories:stories));
for(const {id,chapters,resources,files,config:options} of inputs){
  if(equationFont&&id!=='eq-fallback')continue;
  const config={...defaults,...options};
  const before=performance.now();
  const docs=chapters.map(({markdown})=>p.buildDocument({markdown,resources},config));
  const layout=performance.now()-before;
  for(const variant of variants){
    const warnings=[];
    const name=id+'-'+variant;
    const source={chapters,resources,...metadata,exportId:'word-proof-'+name};
    const run=onWarning=>variant==='facsimile'
      ? word.facsimileDocx({...source,...media?.mediaOptions,...(fonts?{fonts,rasterizeSvg}:{}),docs,onWarning})
      : word.semanticDocx({...source,...media?.mediaOptions,config:docs[0].config,design:variant==='semantic'?'plain':'book',onWarning});
    const start=performance.now();
    const bytes=await run(w=>warnings.push(w));
    const publish=performance.now()-start;
    write(name+'.docx',bytes);
    assert.deepEqual(bytes,await run(()=>{}),name+' deterministic output');
    const read=performance.now();
    const model=word.readDocx(bytes);
    const open=performance.now()-read;
    assert.ok(word.isExportedDocx(bytes),name+' missing map');
    const edits=word.applyDocxEdits(bytes,{chapters});
    const back=performance.now()-read-open;
    const result={id:name,variant,config,...source,files};
    records.push(result);
    write(name+'.json',JSON.stringify({model,edits,warnings})+'\n');
    const stat={id:name,bytes:bytes.length,publish,open,back,pages:docs.reduce((n,d)=>n+d.pages.length,0),
      layout:variant==='facsimile'?layout:null,blocks:model.blocks.length,warnings:warnings.map(w=>w.code),
      editCount:edits.edits.length,unchanged:!edits.changed&&edits.chapters.every((c,i)=>c.markdown===chapters[i].markdown)};
    if(['eq-inline','eq-repeat','marks','pic-png','tbl-body','tbl-body-pipe','tbl-group','tbl-tall','tbl-image-svg','tbl-image-svg-fill','note-body-auto-ccw','figure-note-body-auto-cw'].includes(id)&&process.argv.includes('--bench')){
      stat.samples=[];
      for(let i=0;i<101;i++){
        const at=performance.now();
        const sample=await run(()=>{});
        const made=performance.now();
        word.readDocx(sample);
        const parsed=performance.now();
        word.applyDocxEdits(sample,{chapters});
        stat.samples.push([made-at,parsed-made,performance.now()-parsed]);
        assert.deepEqual(bytes,sample);
      }
    }
    times.push(stat);
  }
}
write('cases.ndjson',records.map(r=>JSON.stringify(r)).join('\n')+'\n');
console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,
  missing:[...missing],times,peakKiB:process.resourceUsage().maxRSS}));
