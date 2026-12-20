// Collect inputs and outputs of the existing 1.x tests. Link callbacks
// are observed on their original calls, never probed again. The only paths
// written here are hashes under an explicit test output directory.
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import {appendFileSync,existsSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../../packages/postext-idml/package.json',import.meta.url));
const {unzipSync}=require('fflate');
const {activeEngineKind}=await import(/* @vite-ignore */ pathToFileURL(require.resolve('postext')).href);
if(!['native','wasm'].includes(process.env.POSTEXT_ENGINE)||activeEngineKind()!==process.env.POSTEXT_ENGINE){
  throw Error('Wrong IDML reference backend '+activeEngineKind());
}
const root=process.env.POSTEXT_CAPTURE_IDML;
const sources=new WeakMap();
const hash=data=>createHash('sha256').update(data).digest('hex');
const asset=data=>({length:data.byteLength,sha256:hash(data)});
function encode(data){
  return JSON.stringify(data,(_,v)=>v instanceof Map?[...v]:v instanceof Uint8Array?asset(v):v);
}
function payload(data){
  if(data==null)return null;
  const digest=hash(data);
  const target=join(root,digest+'.bin');
  if(!existsSync(target))writeFileSync(target,data,{flag:'wx'});
  return digest;
}
export function observeMarks(input,output){
  appendFileSync(join(root,'marks.ndjson'),encode([input,output])+'\n');
  return output;
}
export function rememberSource(doc,input){
  const bytes=new Uint8Array(input);
  const key=hash(encode(unzipSync(bytes)));
  sources.set(doc,{key,bytes,model:hash(encode(doc))});
  return doc;
}
export function observe(doc,opts){
  const source=sources.get(doc);
  if(!source)throw Error('Missing source for IDML reference operation');
  const mutated=hash(encode(doc))!==source.model;
  const {fontFiles,linkBytes,onWarning,...policy}=opts;
  const links=[];
  const fonts=fontFiles?.map(({name,bytes})=>[name,payload(bytes)])??[];
  const options=linkBytes?{...opts,linkBytes(link){
    const value=linkBytes(link);
    links.push([link.name,link.uri??'',payload(value)]);
    return value;
  }}:opts;
  return {options,finish(value){
    // Preserve original output blobs so the bundle writer can run separately.
    for(const bytes of value.files.values())payload(bytes);
    const instance={source:source.key,policy,fonts,links};
    const key=hash(encode(instance));
    const file=join(root,key+'.json');
    const body=encode({...instance,mutated,result:value});
    if(existsSync(file)){
      if(readFileSync(file,'utf8')!==body)throw Error('Non-deterministic conversion '+key);
    }else{
      writeFileSync(file,body,{flag:'wx'});
      writeFileSync(join(root,key+'.idml'),source.bytes,{flag:'wx'});
    }
    return value;
  }};
}
