// Maintainer tool only. Freeze what Postext 1.x says of the formulas of
// crates/engine/tests/math_reference in each of its languages, by its own
// `mathSpeech` in a process for each one.
// Output: the length of the text, then the text packed as raw deflate. For
// each language, a line with its name and style, then a line for each
// formula, which is empty when 1.x names it by its TeX.
// Usage: node rust/migration/math-speech-reference.mjs [output] [formulas.ndjson]
import {execFileSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {deflateRawSync} from 'node:zlib';
const tests=new URL('../crates/engine/tests/',import.meta.url);
const list=process.argv[3]??fileURLToPath(new URL('math_reference/formulas.ndjson',tests));
if(process.argv[2]==='--say'){
  const [,,,,locale,style]=process.argv;
  const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
  const p=await import(pathToFileURL(require.resolve('postext')).href);
  await p.initMathEngine();
  // Its rules tell the console what they cannot read.
  console.log=console.info=console.warn=console.error=()=>{};
  if(!await p.initMathSpeech(locale,style))throw new Error(locale);
  const say=line=>{
    const [tex,display]=JSON.parse(line);
    return (p.mathSpeech(tex,!!display,locale,style)??'').replaceAll('\n',' ');
  };
  process.stdout.write(readFileSync(list,'utf8').trim().split('\n').map(say).join('\n'));
}else{
  const languages=['en','es','ca','fr','de','it','da','nb','nn','sv','af','hi','ko'];
  const sets=[['en','clearspeak'],...languages.map(l=>[l,'mathspeak'])];
  const count=readFileSync(list,'utf8').trim().split('\n').length;
  const own=fileURLToPath(import.meta.url);
  const parts=sets.map(([locale,style])=>{
    const words=execFileSync(process.execPath,[own,'--say',list,locale,style],{encoding:'utf8',maxBuffer:1<<28,stdio:['ignore','pipe','ignore']});
    if(words.split('\n').length!==count)throw new Error(`${locale} ${style}: not a line for each formula`);
    console.log(locale,style,words.split('\n').filter(Boolean).length);
    return `${locale} ${style}\n${words}`;
  });
  const text=Buffer.from(parts.join('\n'));
  const head=Buffer.alloc(4);
  head.writeUInt32LE(text.length);
  const output=process.argv[2]??fileURLToPath(new URL('math_speech/words.bin',tests));
  writeFileSync(output,Buffer.concat([head,deflateRawSync(text,{level:9})]));
  console.log(output,text.length);
}
