// The chapters of a public collection as cases of reference.mjs and of the
// example document_tree, divided in PARTS files OUT/in0.jsonl, in1.jsonl…
//   node chapters.mjs OUT guide [PARTS]          the guide in its twelve languages
//   node chapters.mjs OUT cookbook/es [PARTS]    the Spanish editions of the Cookbook
// presets.ts writes those of the published books.
import {globSync,mkdirSync,readFileSync,writeFileSync} from 'node:fs';
process.env.POSTEXT_RECIPE_FACES='1';
const {load}=await import('../openers/faces.mjs');
const {openBundleZip,readBundle}=await load('bundle/index');
const [,,out,set,parts='1']=process.argv;
const root=new URL('../../../apps/web/public/',import.meta.url).pathname;
const files=Array.from({length:+parts},()=>[]);
let count=0;
const add=item=>files[count++%files.length].push(JSON.stringify(item)+'\n');
async function read(file,options){
  const zip=openBundleZip(readFileSync(root+file));
  const {config,resources=[],chapters}=await readBundle(zip.manifest,zip.readFile,options);
  return {config,chapters,resources:resources.map(({createdAt,updatedAt,...r})=>r)};
}
if(set==='guide'){
  const file='bundles/postext-guide.postext';
  for(const locale of openBundleZip(readFileSync(root+file)).manifest.locales){
    const {chapters,...rest}=await read(file,{locale});
    chapters.forEach((chapter,i)=>add({key:`guide/${locale}/${i}`,locale,chapters:[chapter],...rest}));
  }
}else{
  const [collection,locale]=set.split('/');
  for(const file of globSync(`${collection}/*/${locale}/*.postext`,{cwd:root}).sort()){
    const {chapters,...rest}=await read(file);
    chapters.forEach(({markdown},i)=>add({key:`${file.split('/')[1]}/${locale}/${i}`,markdown,...rest}));
  }
}
mkdirSync(out,{recursive:true});
files.forEach((rows,i)=>writeFileSync(`${out}/in${i}.jsonl`,rows.join('')));
console.log(count+' chapters');
