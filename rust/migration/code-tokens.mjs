// Public, deterministic listing-token controls. Capture both current
// hosts before changing the tokenizer. Run from a built checkout.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const samples=[
  ['js javascript jsx mjs cjs node ts typescript tsx mts cts','@Component\nexport function Foo(x: number) { // 🏮\n  const t = `abc ${x}\nxyz`;\n  return [false, true, null, x=>foo(x), 1.45e-9, .7, 42n, 0xFa, 0b0101, 0o72];\n}\n/* two\nlines */'],
  ['json jsonc json5','{"n":-12.5e9, "field": [false, null, "q\\"x"]} // x\n/* a\n b */'],
  ['py python python3 py3','@wrap.name\nasync def fn(self, y=True):\n    s = r"""text\n  12""" # x\n    return FruitBox(12_444, .123, f"hi {s}")\n'],
  ['bash sh zsh shell ksh','#!/bin/sh\nx () { echo --foo-bar -v "${1}"; }\nif [ -x ./a ]; then source a.b | wc -l; fi\ncd $HOME && ${path:-abc} && echo $? # hello'],
  ['console shell-session shellsession terminal','$ ls\nhello\n% echo hi\n# root\n>>> print(4)\n... ok\nPS c:\\> dir\nuser@host:~$ foo\n> '],
  ['css scss less','/* a */ @media print { .a:hover { color: #aa7; --my-var: -1.2em; x: var(--name) !important; } }'],
  ['html xml svg xhtml vue','<?xml version="1.0"?>\n<!DOCTYPE html><div title="x" disabled>café &amp; &#123; &#xA;</div>\n<!-- c\n d --><a:x b:d=\'z\'/>'],
  ['md markdown','# Title\n  - It is **bold** _and_ `code`.\n> ![a](b) [link](https://example.test/)\n  1. ok\n~~~js\ncode\n~~~\n'],
  ['sql psql mysql sqlite postgresql','SELECT t.x, count(*), "ABC", \'it\'\'s\', TRUE\nFROM t WHERE x IS NOT NULL AND num > 2.4e-9;\n-- test\nCREATE TABLE t(id bigint PRIMARY KEY);'],
  ['rust text unknown', 'fn main() { /* unregistered */ }\n'],
];
let seed=0x75ee6c02;
function random(n){
  seed=(Math.imul(seed,1664525)+1013904223)>>>0;
  return seed % n;
}
const extended=process.argv.includes('--extended');
const count=extended?768:process.argv.includes('--stress')?1500:48;
const fragments=extended?[' ', '\xa0','\u0085','\u2028', '\u2029', '\uFEFF', 'Foo','a','0x0','1.2','123n','0b1','32#','=>','**','//','12.5_x','12.5nF','1e3nX','0.4e2','--','--X:','\\','\\\n','@:h','...','\\\\','\\\u2028','->','\r','::','','-']:['a'];
fragments.push('b','r','X','if','true','def','set','foo','👋','猫','é','é',' ','  ','\t','\n','\n\n','2','0','4_5','#','@','!','*','/','-','+','~','%','|','^','?','<','>','&',':','$','[',']','(',')','{','}','`','"',"'",'=','_',',',';','.', '\\');
const cases=[];
for(const [aliases,sample] of samples){
  for(const lang of aliases.split(' '))cases.push([lang,sample]);
  const lang=aliases.split(' ')[0];
  for(const code of ['', '\n\n','\t\t\t','🚀\nαβ\n','unfinished /**','  \n   ',sample.repeat(3)])cases.push([lang,code]);
  for(let i=0;i<count;i++)cases.push([lang,Array.from({length:12+random(93)},()=>fragments[random(fragments.length)]).join('')]);
}
for(const [i,[language,code]] of cases.entries()){
  const builtin=p.builtinCodeLanguage(language);
  const tokens=p.highlightCode(code,language,true)?.map(row=>row.map(run=>[run.text,run.token??null]))??null;
  assert.equal(tokens!==null,builtin);
  if(tokens)assert.equal(tokens.map(row=>row.map(r=>r[0]).join('')).join('\n'),code);
  console.log(JSON.stringify({id:i,language,code,tokens}));
}
if(process.argv.includes('--bench')){
  const corpus=samples.slice(0,9).map(([names,code])=>[names.split(' ')[0],code.repeat(16)]);
  const times=[];
  let lines=0;
  for(let n=0;n<106;n++){
    const start=performance.now();
    lines=0;
    for(const [lang,code] of corpus)lines+=p.highlightCode(code,lang,true).length;
    if(n>=5)times.push(performance.now()-start);
  }
  times.sort((a,b)=>a-b);
  console.error(JSON.stringify({lines,warmup:5,n:101,unit:'ms',p50:times[50],p95:times[95],p99:times[99]}));
}
