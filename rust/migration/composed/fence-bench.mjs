// Warm authored-text ingestion for both original kernel hosts.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const {chapterParseOptions}=await import(pathToFileURL(require.resolve('postext/bundle')));
const backend=p.activeEngineKind();
assert.equal(backend,process.env.POSTEXT_ENGINE);
const docs=readFileSync(join(process.argv[2],'inputs.ndjson'),'utf8').trim().split('\n').map(s=>JSON.parse(s));
const rows={};
for(const name of ['school-es','idml-reference-0','/org-chart-from-modules/en/']){
  const {key,config,markdown}=docs.find(x=>x.key===name||x.key.includes(name));
  const options=chapterParseOptions(markdown,config);
  const {content}=p.extractFrontmatter(markdown);
  const timings={parse:[],bind:[],check:[]};
  const record=(i,key,fn)=>{
    const start=performance.now(),value=fn();
    if(i>=5)timings[key].push(+(performance.now()-start).toFixed(6));
    return value;
  };
  let counts;
  for(let i=0;i<106;i++){
    const {blocks}=record(i,'parse',()=>p.parseMarkdownWithIssues(content,options));
    const pages=record(i,'bind',()=>p.composedPages(blocks));
    const warnings=record(i,'check',()=>p.checkComposedSlots(pages,config));
    counts=[blocks.length,pages.length,warnings.length];
  }
  rows[key]={counts,bytes:Buffer.byteLength(content),timings};
}
console.log(JSON.stringify({version:process.version,backend,rows,peakKiB:process.resourceUsage().maxRSS}));
