// The working tree of postext, its citation provider and the Sandbox as plain modules in WORK/js,
// file by file and without a check of the types.
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import {cpSync,existsSync,mkdirSync,readFileSync,readdirSync,renameSync,rmSync,statSync,symlinkSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
export const here=fileURLToPath(new URL('.',import.meta.url)),root=join(here,'../../..');
export const work=process.env.POSTEXT_SANDBOX_WORK??join(root,'rust/target/sandbox-engine');
const PACKAGES=['postext','postext-sandbox','postext-citeproc'];
const files=function*(dir){for(const f of readdirSync(dir,{withFileTypes:true}).sort((a,b)=>a.name<b.name?-1:1)){
  if(/^(__tests__|__fixtures__|__bench__|fixtures)$/.test(f.name)||/\.(test|bench|d)\.tsx?$/.test(f.name))continue;
  const path=join(dir,f.name);if(f.isDirectory())yield* files(path);else yield path;}};
// Only the adapter of the native engine: 1.x does not run it.
const NATIVE=/\/(vdt|worker)\/native[A-Z]\w*\.ts$/;
/** What the recorded documents of 1.x depend on: its sources and the recorder. */
export function stampOf(){
  const sum=createHash('sha256');
  const own=['record.mjs','host.mjs','books.mjs','modules.mjs','document.mjs','made/books.mjs'].map(f=>join(here,f));
  for(const file of [...PACKAGES.flatMap(p=>[...files(join(root,'packages',p,'src'))]),...own])if(!NATIVE.test(file))sum.update(file.slice(root.length)).update(readFileSync(file));
  return sum.digest('hex').slice(0,16);
}
/** One value for each state of the packages. */
const stateOf=()=>{const sum=createHash('sha256').update(readFileSync(join(here,'modules.mjs')));
  for(const p of PACKAGES)for(const file of files(join(root,'packages',p,'src')))sum.update(file).update(readFileSync(file));return sum.digest('hex');};
const FONTS=`const files=new Map();
export const putFontFile=async f=>{files.set(f.fileId,f);};
export const putFontFiles=async l=>{for(const f of l)files.set(f.fileId,f);};
export const getFontFile=async id=>files.get(id)??null;
export const deleteFontFile=async id=>{files.delete(id);};
export const listFontFiles=async()=>[...files.values()];
export const pruneFontFiles=async()=>{};
let n=0;export const generateFontFileId=()=>'font-'+(++n);
export const formatFromFilename=name=>{const x=name.toLowerCase().split('.').pop();return ['ttf','otf','woff','woff2'].includes(x)?x:null;};
`;
export function writeModules(){
  const out=join(work,'js'),mark=join(out,'state'),state=stateOf();
  if(existsSync(mark)&&readFileSync(mark,'utf8')===state)return;
  const ts=createRequire(join(root,'packages/postext/package.json'))('typescript');
  const part=out+'.part';rmSync(part,{recursive:true,force:true});
  const modules=join(part,'node_modules');
  for(const name of PACKAGES){
    const pkg=join(root,'packages',name),to=join(modules,name),src=join(pkg,'src'),dist=join(pkg,'dist');
    const put=(file,text)=>{mkdirSync(join(file,'..'),{recursive:true});writeFileSync(file,text);};
    for(const file of files(src)){
      const dest=join(to,'dist',file.slice(src.length));
      if(!/\.tsx?$/.test(file)){put(dest,readFileSync(file));continue;}
      const {outputText}=ts.transpileModule(readFileSync(file,'utf8'),{fileName:file,compilerOptions:{module:ts.ModuleKind.ESNext,target:ts.ScriptTarget.ES2022,jsx:ts.JsxEmit.ReactJSX,verbatimModuleSyntax:false}});
      put(dest.replace(/\.tsx?$/,'.js'),outputText);
    }
    // What the build of the package adds beside its modules.
    const add=(from,dest)=>{for(const f of readdirSync(from)){const a=join(from,f),b=join(dest,f);
      if(statSync(a).isDirectory())add(a,b);else if(/\.(wasm|json)$|mathjax\.js$/.test(f)&&!existsSync(b)){mkdirSync(dest,{recursive:true});cpSync(a,b);}}};
    if(!existsSync(dist))throw new Error(`packages/${name} has no dist: run pnpm build first`);
    add(dist,join(to,'dist'));
    cpSync(join(pkg,'package.json'),join(to,'package.json'));
    for(const d of ['icc','assets'])if(existsSync(join(pkg,d)))symlinkSync(join(pkg,d),join(to,d));
    for(const d of readdirSync(join(pkg,'node_modules')))if(!d.startsWith('.')&&!/^postext/.test(d)&&!existsSync(join(modules,d)))symlinkSync(join(pkg,'node_modules',d),join(modules,d));
  }
  for(const d of readdirSync(join(root,'packages')))if(/^postext-/.test(d)&&!PACKAGES.includes(d))symlinkSync(join(root,'packages',d),join(modules,d));
  writeFileSync(join(modules,'postext-sandbox/dist/storage/fontStorage.js'),FONTS);  // Node has no IndexedDB.
  writeFileSync(join(part,'state'),state);
  rmSync(out,{recursive:true,force:true});renameSync(part,out);
}
