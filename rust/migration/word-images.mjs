// Optional Word controls with files supplied by the calling application.
// No network or platform fonts. The two tiny raster samples are also used
// in the project's browser image-metadata tests.
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const {Resvg}=require('@resvg/resvg-js');
const read=path=>new Uint8Array(readFileSync(new URL('../../packages/postext/src/__tests__/'+path,import.meta.url)));
const svg='<svg xmlns="http://www.w3.org/2000/svg" width="60" height="30" viewBox="0 0 60 30"><rect width="60" height="30" fill="#227799"/><path d="M5 5H55V25Z" fill="#bbee66"/></svg>';
const files={
  'a.png':read('raster/fixtures/src.png'),
  'b.jpg':read('bundle/fixtures/jfif-300.jpg'),
  'c.svg':new TextEncoder().encode(svg),
  'wrong.dat':new Uint8Array([0x61,0x62,0x63]),
};
const place={position:'here',align:'left'};
function resource(id,fileId,fields={}){
  const vector=fileId.endsWith('.svg');
  const jpeg=fileId.endsWith('.jpg');
  return {
    id,kind:vector?'svg':'bitmap',typeId:'figure',createdAt:0,updatedAt:0,placement:place,
    altText:'Blue area & "triangle" <'+id+'>',
    ...(vector?{svg:{width:60,height:30,fileId}}:{bitmap:{fileId,width:jpeg?4:20,height:jpeg?3:10,format:jpeg?'jpeg':'png'}}),
    ...fields,
  };
}
const item=(id,...resources)=>({
  id:'pic-'+id,resources,
  files:Object.fromEntries(resources.flatMap(r=>{
    const key=(r.svg??r.bitmap).fileId;
    return files[key]?[[key,Buffer.from(files[key]).toString('base64')]]:[];
  })),
  chapters:[{id:'one.md',title:'Dawn',markdown:['An illustration.',...resources.map(r=>'::resource{id="'+r.id+'"}'),'The end.'].join('\n\n')}],
});
export const mediaStories=[
  item('png',resource('pic','a.png')),
  item('jpeg',resource('still','b.jpg')),
  item('svg',resource('art','c.svg')),
  item('crop',resource('pic','a.png',{crop:{x:0.25,y:0.125,width:0.625,height:0.75}})),
  item('same',resource('again','a.png'),resource('other','a.png')),
  item('mix',resource('a','a.png'),resource('b','b.jpg'),resource('c','c.svg')),
  item('caption',resource('pic','a.png',{caption:'One *red* spot.'})),
  item('missing',resource('pic','none.png')),
  item('unknown',resource('pic','wrong.dat')),
];
export const mediaOptions={
  resourceBytes:id=>files[id],
  rasterizeSvg:async(svg,w)=>new Uint8Array(new Resvg(svg,{fitTo:{mode:'width',value:w},font:{loadSystemFonts:false}}).render().asPng()),
};
