// The standard page omits per-glyph payloads. Time both projections and
// report their encoded sizes outside the timed section.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,statSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';

const [file,...flags]=process.argv.slice(2);
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const backend=file.endsWith('.node')?'node':'wasm';
const api=backend==='node'?require(resolve(file)):(await WebAssembly.instantiate(readFileSync(file))).instance.exports;
const library=new SessionLibrary(api);
const session=library.session();
const source=String.raw`Été $x^2 + 1$ ici.

$$\frac{a}{b}\tag{A}$$

| Item | Cost |
| :--- | ---: |
| Tea | 12 |
| Rice | 25 |`;
const font=name=>readFileSync(new URL('../../packages/postext-cli/fonts/'+name,import.meta.url));
const samples={},bytes={},hashes={},iterations=101;
function measure(name,read) {
  const values=samples[name]=[];
  let result;
  for(let i=0;i<iterations;++i){
    const t=performance.now();
    result=read();
    values.push(+(performance.now()-t).toFixed(6));
  }
  const encoded=JSON.stringify(result);
  hashes[name]=createHash('sha256').update(encoded).digest('hex');
  bytes[name]=Buffer.byteLength(encoded);
  return result;
}
try{
  session.registerFont(font('EBGaramond-400.ttf'),{family:'EB Garamond'});
  session.registerFont(font('OpenSans-600.ttf'),{family:'Open Sans',weight:600});
  session.open(source,{config:{layout:{layoutType:'single'},bodyText:{hyphenation:{enabled:false}}}});
  assert.equal(session.compose().pages,1);
  const summary=measure('summary',()=>session.summary());
  const page=measure('page',()=>session.page(0));
  const detail=measure('detail',()=>session.page(0,true));
  const line=measure('line',()=>session.line(0,0,0,true));
  assert.equal(summary.revision,0);
  assert.equal(page.fragments[0].lines[0].runs,undefined);
  assert.deepEqual(line,detail.fragments[0].lines[0]);
  assert.equal(line.text,'Été \ufffc ici.');
  assert.equal(detail.fragments[1].role,'formula');
  const table=detail.fragments[2].object;
  assert.equal(table.kind,'table');
  assert.equal(table.cells.length,6);
  const equations=detail.fragments.flatMap(f=>f.lines.flatMap(l=>l.runs.filter(r=>r.equation)));
  const coverage={equations:equations.length,rules:table.rules!==undefined,
    sourceColumns:table.cells.filter(c=>c.sourceColumn!=null).length,letterSpacing:line.letterSpacing!==undefined};
  if(flags.includes('--baseline')){
    assert.deepEqual(coverage,{equations:0,rules:false,sourceColumns:0,letterSpacing:false});
  }else{
    assert.deepEqual(coverage,{equations:2,rules:true,sourceColumns:6,letterSpacing:true});
    const run=line.runs.findIndex(r=>r.equation);
    const math=measure('equation',()=>session.request('equation',{page:0,fragment:0,line:0,run}));
    assert.equal(math.tex,'x^2 + 1');
    assert.match(math.mathml,/<msup>/);
    assert.equal(equations[0].equation.mathml,undefined);
    assert.equal(equations[0].equation.width,equations[0].advance);
    assert.equal(equations[1].equation.display,true);
    assert.equal(table.cells[1].alignment,'right');
  }
  console.log(JSON.stringify({protocol:api.px_version(),backend,runtime:process.version,binaryBytes:statSync(file).size,
    iterations,coverage,bytes,hashes,samples}));
}finally{session.close();}
