// The chapters of every published recipe, one case in each line, for
// reference.mjs and the example document_tree.
//   node public.mjs OUT [LANGUAGE …]
import {createWriteStream,globSync,readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
const {load}=await import('../openers/faces.mjs');
const {openBundleZip,readBundle}=await load('bundle/index');
const root=fileURLToPath(new URL('../../../apps/web/public/cookbook/',import.meta.url));
const [,,file,...languages]=process.argv;
const out=createWriteStream(file);
let count=0;
for(const name of globSync('*/*/*.postext',{cwd:root}).sort()){
  if(languages.length&&!languages.includes(name.split('/')[1]))continue;
  const zip=openBundleZip(readFileSync(root+name));
  const {config,resources=[],chapters}=await readBundle(zip.manifest,zip.readFile);
  const known=resources.map(({createdAt,updatedAt,...rest})=>rest);
  chapters.forEach(({markdown},i)=>{out.write(JSON.stringify({key:`${name}#${i}`,markdown,config,resources:known})+'\n');count++;});
}
out.end(()=>console.log(count,'chapters'));
