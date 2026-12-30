// The layout worker of the Sandbox in Node: its own module, its client and its
// messages, over a Worker that answers on this thread. HarfBuzz measures the
// text from the font files, as it does by default (measureMode.ts).
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {root,work} from './modules.mjs';
export const load=(pkg,name)=>import(pathToFileURL(join(work,'js/node_modules',pkg,'dist',name+'.js')));

// The files that the network gives are kept (the fonts of the guide).
export const asked=[];
const real=globalThis.fetch;
globalThis.fetch=async(url,init)=>{
  const href=String(url);
  if(href.startsWith('file:')||href.startsWith('data:'))return real(url,init);
  asked.push(href);
  const file=join(work,'net',createHash('sha256').update(href).digest('hex').slice(0,24));
  if(!existsSync(file+'.type')){
    const answer=await real(url,init);
    if(!answer.ok)return answer;
    mkdirSync(join(work,'net'),{recursive:true});
    writeFileSync(file,new Uint8Array(await answer.arrayBuffer()));writeFileSync(file+'.type',answer.headers.get('content-type')??'');
  }
  return new Response(readFileSync(file),{status:200,headers:{'content-type':readFileSync(file+'.type','utf8')}});
};

const postext=await load('postext','index');
const shaping=await load('postext','shaping/index');
/** Fonts without a file, which the canvas of Node measures. */
export const unmeasured=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>{unmeasured.add(f);}});
const measuring=Object.getPrototypeOf(new OffscreenCanvas(1,1).getContext('2d'));
globalThis.OffscreenCanvasRenderingContext2D=measuring.constructor;
// A browser also paints: 1.x compares the ink of vowel marks pixel by pixel
// (measureInkProfile), and takes the boxes of the words without a canvas.
const {createCanvas,GlobalFonts}=createRequire(join(root,'packages/postext-cli/package.json'))('@napi-rs/canvas');
const sheet=createCanvas(1,1).getContext('2d');
Object.assign(measuring,{
  setTransform(){},
  clearRect(x,y,width,height){
    if(sheet.canvas.width<width)sheet.canvas.width=width;
    if(sheet.canvas.height<height)sheet.canvas.height=height;
    sheet.clearRect(x,y,width,height);
  },
  fillText(text,x,y){for(const key of ['font','direction','fontKerning','letterSpacing','wordSpacing'])if(this[key]!==undefined)sheet[key]=this[key];
    if(this.lang)sheet.lang=this.lang;sheet.fillStyle='#000';sheet.textAlign='left';sheet.textBaseline='alphabetic';sheet.fillText(text,x,y);},
  getImageData(...area){return sheet.getImageData(...area);},
});
// The root of an SVG, whose size svgIntrinsic.ts reads.
globalThis.DOMParser=class{parseFromString(text){
  const tag=/<svg\b([^>]*)>/i.exec(text.replace(/<!--[\s\S]*?-->/g,''));
  const get=n=>tag?(new RegExp('(?:^|\\s)'+n+'\\s*=\\s*("([^"]*)"|\'([^\']*)\')').exec(tag[1])?.slice(2).find(x=>x!==undefined)??null):null;
  return {getElementsByTagName:()=>[],documentElement:tag?{tagName:'svg',getAttribute:get}:null};}};
globalThis.FontFace=class{constructor(family,source,d={}){Object.assign(this,{family,weight:d.weight??'400',style:d.style??'normal',unicodeRange:d.unicodeRange??'U+0-10FFFF',status:'unloaded'});}
  async load(){this.status='loaded';return this;}};
globalThis.fonts=Object.assign(new Set(),{load:async()=>[],check:()=>true});
globalThis.fonts.ready=Promise.resolve(globalThis.fonts);
// The size of a picture, which a browser reads by decoding it.
const {bitmapInfo}=await load('postext','bundle/index');
globalThis.createImageBitmap=async blob=>({...bitmapInfo(new Uint8Array(await blob.arrayBuffer())),close(){}});

let toWorker;const toPage=new Set();
globalThis.self=globalThis;
globalThis.addEventListener=(kind,fn)=>{if(kind==='message')toWorker=fn;};
globalThis.postMessage=(msg,transfer)=>{const data=structuredClone(msg,{transfer:transfer??[]});setImmediate(()=>{for(const fn of toPage)fn({data});});};
globalThis.close=()=>{};
await load('postext','worker/layout.worker');
// `postext-citeproc/register`, for this copy of the engine.
const {createCiteprocEngine,STYLES,LOCALES}=await import(pathToFileURL(join(root,'packages/postext-citeproc/dist/index.js')));
postext.setCitationEngineLoader(async()=>{postext.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));});
const worker={
  addEventListener(kind,fn){if(kind==='message')toPage.add(fn);},removeEventListener(){},terminate(){},
  postMessage(msg,transfer){const data=structuredClone(msg,{transfer:transfer??[]});setImmediate(()=>toWorker({data}));},
};
const {createLayoutWorker}=await load('postext','worker/client');
export const handle=createLayoutWorker({worker,measure:'harfbuzz'});
const register=handle.registerFonts;
handle.registerFonts=list=>{
  for(const {buffer,family,weight,style,unicodeRange} of list)GlobalFonts.register(Buffer.from(new Uint8Array(buffer)),family,{weight:String(weight??400),style:style??'normal',...unicodeRange?{unicodeRange}:{}});
  return register.call(handle,list);
};
