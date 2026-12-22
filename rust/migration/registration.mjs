// Print registration and archival colour with the original 1.x builder
// and writer or the Rust session. Keep inputs stable across both paths.
import assert from 'node:assert/strict';
import {readFileSync,mkdirSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {inlineFace,families} from './composed/inline-inputs.mjs';

const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const [dir,binary]=process.argv.slice(2).filter(s=>s!=='--smoke');
const t=()=>performance.now();
const font=readFileSync(inlineFace);
const profile=readFileSync('apps/web/public/icc/fogra39.icc');
const markdown='Un puerto al amanecer.';
const date='2026-01-01T00:00:00.000Z';
const metadata={title:'Alba',language:'es',date:date.slice(0,10)};
const src=readFileSync(new URL('./composed/reflow.json',import.meta.url),'utf8');
const lib=await (async()=>{
  if(binary){
    const {SessionLibrary}=await load('postext/session');
    const api=binary.endsWith('.wasm')
      ?await SessionLibrary.fromWasm(readFileSync(binary))
      :new SessionLibrary(require(resolve(binary)));
    return (config,pdf)=>{
      const s=api.session();
      for(const family of families)s.registerFont(font,{family});
      const preset={version:1,id:'book',name:'Alba',locale:'es',configVersion:29,
        markdown:'one.md',config,metadata};
      const files=[['preset.json',Buffer.from(JSON.stringify(preset))],['one.md',Buffer.from(markdown)],
        ['output.icc',profile]];
      s.openProject(files);
      assert.equal(s.compose().pages,1);
      const opts={embedFonts:true,pdf:{...pdf,viewerActions:false,
        ...(pdf.colorSpace==='cmyk'?{profileFile:'output.icc'}:{})}};
      return {run:()=>s.export('pdf',opts),read:()=>s.exportDiagnostics().map(d=>d.code),close:()=>s.close()};
    };
  }
  const p=await load('postext'),shaping=await load('postext/shaping'),writer=await load('postext-pdf');
  assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
  await shaping.measureWithFontFiles();
  for(const family of families)for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,font);
  return (config,{colorSpace})=>{
    const v=p.buildDocument({markdown,metadata},config);
    assert.equal(v.pages.length,1);
    const warnings=[];
    const opts={date:new Date(date),fontProvider:async()=>new Uint8Array(font),
      colorSpace,onWarning:w=>warnings.push(w.kind),
      ...(colorSpace==='cmyk'?{outputProfile:new Uint8Array(profile)}:{})};
    return {run:()=>writer.renderToPdf(v,opts),read:()=>warnings.slice(),close:()=>{}};
  };
})();
mkdirSync(dir);
const rows=[];
for(const mode of ['rgb','grayscale','cmyk','pdfx4']){
  for(const group of ['default','1b','2u','3u','4','no-marks']){
    if(mode==='pdfx4'&&!['default','2u'].includes(group))continue;
    const id=mode+'-'+group;
    const {config}=JSON.parse(src);
    const colorSpace=mode==='pdfx4'?'cmyk':mode;
    config.page.height.value=224;
    config.page.cutLines={enabled:group!=='no-marks',bleed:{value:3,unit:'mm'}};
    const conformance=group==='default'?[]:['pdfa-'+(group==='no-marks'?'2u':group)];
    config.pdfGeneration={conformance,forceColorSpace:true,colorSpace};
    if(mode==='pdfx4')config.print={standard:'pdfx4',outputProfile:'fogra39'};
    const job=lib(config,{conformance,colorSpace});
    try{
      const data=await job.run();
      const warnings=job.read();
      writeFileSync(join(dir,id+'.pdf'),data,{flag:'wx'});
      const ms=[];
      if(group==='2u'&&!process.argv.includes('--smoke')){
        for(let i=0;i<106;i++){
          const start=t();
          const out=await job.run();
          const elapsed=t()-start;
          assert.ok(out.byteLength>0);
          if(i>=5)ms.push(+elapsed.toFixed(6));
        }
      }
      rows.push({id,config,size:data.byteLength,warnings,ms});
    }finally{job.close()}
  }
}
writeFileSync(join(dir,'results.json'),JSON.stringify(rows,null,2)+'\n',{flag:'wx'});
console.log(dir,rows.length);
