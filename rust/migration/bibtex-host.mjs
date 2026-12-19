// Read the projection emitted by project-host.mjs. No new links or archives.
import {strict as assert} from 'node:assert';
import {createReadStream,readFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const inputs=new Set();
function extract(md) {
  for(const [,body] of md.matchAll(/^:::references.*?\n([\s\S]*?)\n:::/gm))
    if(body.trimStart().startsWith('@'))inputs.add(body);
}
for await (const line of createInterface({input:createReadStream(process.argv[2])}))
  for(const c of JSON.parse(line).chapters)extract(c.markdown);
for(const name of ['article.md','book/03-back.md'])
  extract(readFileSync(new URL('../../packages/postext/src/jats/__fixtures__/'+name,import.meta.url),'utf8'));
const corpus=inputs.size;
const authors=['Smith, J. and Doe, Jane and others','{World Health Organization} and {R and D}',
  '夏目 漱石 and 金素月 and 王 小明','A. Ludwig van Beethoven','von Neumann, Jr, John',
  "O'Neill, Jane and {Acme, Inc.}",String.raw`de Garc\'ia, Mar\'ia and Fran\c{c}ois M\"uller`];
const types='article book mvbook booklet inbook incollection inproceedings conference proceedings collection manual phdthesis mastersthesis thesis techreport report unpublished misc online electronic www patent dataset software standard periodical legislation jurisdiction unknown'.split(' ');
for(const [i,t] of types.entries())for(const [k,a] of authors.entries()){
  inputs.add(String.raw`@string{prefix = "V."} @preamble{"included"} @comment{a {b}}
@`+t+String.raw`(abc, author={`+a+String.raw`}, title=prefix # { \v s \aa{} \& \textit{More} --- test},
  number = 4, chapter = 1, pages = {7 -- 8, 10-12}, doi={https://dx.doi.org/10.0000/foo_bar},
  url={https://example.org/a~b}, langid={`+['spanish','british','traditional chinese','ngerman','brazilian','french','el'][k]+
  '}, year=2001, month='+(i%12+1)+')');
}
for(const bad of ['@book{a, title={Unclosed}','@article{, author={Missing}}','♣😀 @book{k, wrong , #}',
  '@book{key, % a comment\n title = "a {quote} and \\"value", year={in press}}'])inputs.add(bad);
const samples=[];
let items=0,issues=0,bytes=0;
for(const source of inputs){
  const read=[];
  const data=p.parseBibtex(source,read);
  items+=data.length;issues+=read.length;bytes+=Buffer.byteLength(source);
  console.log(JSON.stringify({source,items:data,issues:read}));
}
for(let i=0;i<101;i++){
  const start=performance.now();
  let n=0;
  for(const src of inputs)n+=p.parseBibtex(src).length;
  samples.push(+(performance.now()-start).toFixed(6));
  assert.equal(n,items);
}
console.error(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),node:process.version,
  corpus,inputs:inputs.size,items,issues,bytes,msPerPass:samples,peakKiB:process.resourceUsage().maxRSS}));
