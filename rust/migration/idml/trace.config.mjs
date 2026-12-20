// Optional test-only instrument. Transform only the source modules
// in the Vitest graph and fail on an unrecognized entry point. Production
// sources, distributed packages and the original tests remain untouched.
import {fileURLToPath} from 'node:url';
import {isAbsolute} from 'node:path';
const root=fileURLToPath(new URL('../../../packages/postext-idml/',import.meta.url));
const recording=fileURLToPath(new URL('trace.mjs',import.meta.url));
if(!isAbsolute(process.env.POSTEXT_CAPTURE_IDML??''))throw Error('Use an absolute, new scratch directory');
function replace(source,pattern,replacement){
  const next=source.replace(pattern,replacement);
  if(next===source)throw Error('Unrecognized IDML test entry point '+pattern);
  return next;
}
export default {
  root,
  plugins:[{name:'capture-idml-operations',enforce:'pre',transform(code,id){
    if(id===root+'src/import/marks.ts'){
      code=replace(code,"return render(segs, 0, { out: '', brackets: 0 });",
        "return observeMarks(input,render(segs, 0, { out: '', brackets: 0 }));");
      return {code:'import {observeMarks} from '+JSON.stringify(recording)+';\n'+code,map:null};
    }
    if(id===root+'src/read/index.ts'){
      code=replace(code,'  return doc;','  return rememberSource(doc,input);');
      return {code:'import {rememberSource} from '+JSON.stringify(recording)+';\n'+code,map:null};
    }
    if(id===root+'src/import/index.ts'){
      code=replace(code,'  const ctx = new Context(doc, options);',
        '  const operation = observe(doc,options); options = operation.options;\n  const ctx = new Context(doc, options);');
      code=replace(code,/return (\{ name, locale, layout, reason, config, chapters, resources: ctx.resources, files: ctx.files, fonts, missingLinks: .*?, report \});/,'return operation.finish($1);');
      return {code:'import {observe} from '+JSON.stringify(recording)+';\n'+code,map:null};
    }
  }}],
  test:{
    environment:'node',
    include:['src/import/tests/*.test.ts','src/roundtrip.test.ts','src/export/conditions.test.ts','src/package/archive.test.ts'],
    server:{deps:{external:[/\/packages\/postext[^/]*\/dist\//]}},
    testTimeout:120_000,fileParallelism:false,
  }
};
