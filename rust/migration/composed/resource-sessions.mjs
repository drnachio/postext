// Compare the native Rust example to both session bindings. Retain the
// actual exports in a new directory so separate readers can inspect them.
import {strict as assert} from 'node:assert';
import {readFileSync,mkdirSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join,resolve} from 'node:path';
import {inlineFace,families} from './inline-inputs.mjs';
import {projectSession} from './reflow-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasm,addon,inputs,recording,dir,mode]=process.argv.slice(2);
assert.ok(mode==='--before'||mode==='--placed');
const placed=mode==='--placed';
const read=path=>readFileSync(path,'utf8').trim().split('\n').map(line=>JSON.parse(line));
const cases=read(inputs);
const controls=new Map(read(recording).map(r=>[r.key,r.controls]));
assert.equal(cases.length,96);
const library={wasm:await SessionLibrary.fromWasm(readFileSync(wasm)),node:new SessionLibrary(require(resolve(addon)))};
const bytes=readFileSync(inlineFace);
// Keep the original missing-alt controls. A second run supplies a described
// picture in the same slot and requests paired PDF/A and PDF/UA profiles.
const described=process.argv.includes('--described');
const alt='Velero azul con una vela triangular.';
const svg=Buffer.from(described
  ? "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='14'><path d='M38 10h24l-4 4H42ZM49 0L38 9h11Z' fill='#2360a4'/></svg>"
  : "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='14'/>");
const samples=['after-page','after-default','before-page','prefix-folio','implicit-page',
  'anchor-folio','after-words','custom-capital','unnumbered-page'];
const formats=['html-flow','epub','brf','pef','jats','bits','docx','docx-semantic','idml'];
if(!process.argv.includes('--without-pdf')){
  formats.push('pdf');
  if(described)formats.push('pdf2');
}
mkdirSync(dir);
for(const [host,lib] of Object.entries(library)){
  const folder=join(dir,host);
  mkdirSync(folder);
  let queries=0,exports=0;
  for(const {key,refKey,config,resources,markdown,start,from,to} of cases) {
    const s=lib.session();
    try{
      for(const family of families)s.registerFont(bytes,{family});
      const manifest={name:'Puerto',id:'puerto',version:1,configVersion:29,locale:'es',markdown:'one.md',config,resources};
      if(described)manifest.resources=resources.map(r=>({...r,altText:alt}));
      s.openProject([['preset.json',Buffer.from(JSON.stringify(manifest))],['one.md',Buffer.from(markdown)],['ship.svg',svg]]);
      if(placed)assert.equal(s.capabilities().referencePlacement,true);
      let result=s.compose();
      for(const [i,control] of controls.get(key).entries()){
        if(i)result=s.edit({chapter:0,unit:'utf8',start,end:start+Buffer.byteLength(from),text:to});
        const expected=control.target;
        const t=s.target(refKey,placed);
        const block=s.block(...t.block);
        assert.equal(s.target('unknown'),null);
        const loc=placed?t.location:block.locations[0];
        const page=s.page(loc[0]);
        assert.deepEqual(t.block,[0,expected.block],key);
        assert.deepEqual(loc,[expected.page,expected.fragment],key);
        assert.equal(page.label,expected.folio,key);
        assert.equal(page.fragments[loc[1]].anchor,expected.anchor,key);
        if(placed){
          const legacy=s.target(refKey);
          const {pageLabel,location,...rest}=t;
          assert.equal(pageLabel,expected.folio);
          assert.deepEqual(rest,legacy);
          assert.ok(!('location' in legacy));
          assert.deepEqual(s.target('#'+refKey,true),t);
          if(expected.resource)assert.equal(page.fragments[loc[1]].role,'figure');
        }
        const lines=[];
        assert.equal(result.pages,control.pages);
        for(let p=0;p<result.pages;p++){
          const info=s.page(p);
          lines.push(...projectSession({...info,fragments:info.fragments.filter(f=>f.role==='paragraph')}));
        }
        assert.deepEqual(lines,control.lines,key);
        queries++;
        if(i===0&&samples.includes(key)){
          const issues={};
          for(const format of formats){
            const pdf=format==='pdf'||format==='pdf2';
            const options={embedFonts:pdf};
            if(pdf&&described){
              const conformance=format==='pdf'?['pdfa-2u','pdfua-1']:['pdfa-4','pdfua-2'];
              options.pdf={conformance,viewerActions:false,colorSpace:'grayscale'};
            }
            const data=s.export(pdf?'pdf':format,options);
            assert.ok(data.length>0);
            issues[format]=s.exportDiagnostics().map(d=>d.code);
            if(pdf)assert.equal(issues[format].includes('pdfMissingAlt'),!described&&expected.resource);
            const file=key+'.'+format;
            writeFileSync(join(folder,file),data,{flag:'wx'});
            if(host==='node')assert.ok(Buffer.from(data).equals(readFileSync(join(dir,'wasm',file))),file);
            exports++;
          }
          writeFileSync(join(folder,key+'.diagnostics.json'),JSON.stringify(issues,null,2)+'\n',{flag:'wx'});
        }
      }
    } finally {s.close();}
  }
  console.log(host,queries,'states',exports,'exports');
}
