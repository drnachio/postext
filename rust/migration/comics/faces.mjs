import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {p} from './capture.mjs';

const root=process.env.POSTEXT_LETTER_DIST;
assert(root,'set POSTEXT_LETTER_DIST to a fresh tsc output directory');
const read=name=>import(pathToFileURL(join(root,name+'.js')));
const engine=await read('knuthPlass/wasm/engine');
assert.equal(engine.activeEngineKind(),p.activeEngineKind());
const fonts=await read('shaping/index');
const missing=new Set();
await fonts.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const illustrated=process.argv.includes('--illustrated');
const manifest=JSON.parse(readFileSync(new URL(illustrated?'./sheet-faces.json':'./rank-faces.json',import.meta.url)));
export async function registerFaces(records){
 for(const {family,weight,italic,path,sha256} of records){
  const packed=readFileSync(illustrated?join(process.env.POSTEXT_SHEET_FONTS,path):new URL('../../../'+path,import.meta.url));
  assert.equal(createHash('sha256').update(packed).digest('hex'),sha256,path);
  const bytes=path.endsWith('.woff2')?await fonts.decompressWoff2(packed):packed;
  assert(fonts.noteMeasuredFace(family,weight,italic?'italic':'normal',bytes),path);
 }
}
await registerFaces(manifest);
export {fonts,manifest,missing,read};
