// Capture the original public builder, physical artwork and encoded module runs separately.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {families,inlineFace} from './inline-inputs.mjs';
import {quantiles} from './reflow-inputs.mjs';

const args=new Set(process.argv.slice(2));
const base=JSON.parse(readFileSync(new URL('./reflow.json',import.meta.url))).config;
base.page.height.value=224;
const dim=value=>({value,unit:'pt'});
const color=hex=>({hex,model:'hex'});
const yt='https://youtu.be/AbC_123-Xyz?t=1m9s';
const fileLink='https://example.org/seas/reef.mp4';
const inputs=[];
function add(key,source,url,props={}){
  const {video={},poster=false,style={},placement={position:'here'},compact=false}=props;
  const meta={source,...url!==null?{url}:{},...video};
  const item={id:'ship',typeId:'figure',kind:'video',caption:'Costa.',altText:'Velero',
    placement,createdAt:0,updatedAt:0,video:meta};
  if(compact){
    if(source==='file')item.file='reel.mp4';
    if(poster)Object.assign(item,{poster:'lamp.png',width:160,height:90});
  }else{
    if(source==='file'&&props.local!==false)Object.assign(meta,{fileId:'reel.mp4',format:'mp4'});
    if(poster)meta.poster={fileId:'lamp.png',format:'png',width:160,height:90};
  }
  inputs.push({key,compact,config:{...base,videoStyle:style},resource:item,
    markdown:'Alba.\n\n::resource{id="ship"}\n\nSur.'});
}
for(const compact of [false,true])for(const poster of [false,true]){
  const name=(compact?'compact-':'expanded-')+(poster?'poster-':'empty-');
  add(name+'watch','youtube',yt,{poster,compact});
  add(name+'local','file',fileLink,{poster,compact});
  add(name+'private','file',null,{poster,compact});
  add(name+'vimeo','vimeo','https://vimeo.com/123456/abC0123de#t=18s',{poster,compact});
}
for(const [i,position] of ['top-left','top','top-right','left','center','right','bottom-left','bottom','bottom-right'].entries()){
  const style={playMark:{position,shape:['circle','triangle','rounded'][i%3],size:dim(i===0?300:22),
    inset:dim(3),color:color('#ffb723'),background:color('#143a21'),backgroundOpacity:i/7},
    qr:{position,size:dim(i===0?300:31),radius:dim(i===0?50:1.75),inset:dim(3),
      quietZone:i===8?11:i+0.25,errorCorrection:['L','M','Q','H'][i%4],
      color:color('#003911'),background:color('#fffef3')}};
  add('placement-'+position,'youtube',yt,{style,poster:i%2===0});
}
for(const [key,source,url,props] of [
  ['shorts','youtube','youtube.com/shorts/AbC_123-Xyz#t=1m3s',{video:{start:0,end:88}}],
  ['watch','youtube','music.youtube.com/watch?v=AbC_123-Xyz&t=12s',{video:{start:3,end:23}}],
  ['privacy','youtube','https://www.youtube-nocookie.com/embed/AbC_123-Xyz?start=12',
    {video:{player:{privacy:false,autoplay:true,loop:true,controls:false,muted:true}},style:{linkPoster:false}}],
  ['channel','vimeo','vimeo.com/channels/sea/38827?x=3#t=2m3s',
    {video:{start:4,end:9,player:{controls:false,autoplay:true,muted:true,loop:true}},style:{html:'poster'}}],
  ['unlisted','vimeo','https://player.vimeo.com/video/81726?h=a1b2c3&t=71',{}],
  ['invalid','youtube','https://vimeo.com/12',{}],
  ['absent','youtube',null,{}],
  ['unrecognized','vimeo','vimeo.com/not-a-number',{}],
  ['file-only','file',null,{poster:true}],
  ['hls','file','https://example.org/reef.M3U8?source=1',{local:false}],
  ['webm','file','https://example.org/reef.webm',{local:false}],
  ['base','file','https://example.org/',{local:false}],
  ['file-timed','file',fileLink+'#t=1,2',{video:{start:10,end:80}}],
  ['file-space','file',' '+fileLink+' ',{local:false}],
  ['file-unsafe','file','data:text/plain,video',{local:false}],
  ['no-play','file',fileLink,{style:{playMark:{enabled:false}}}],
  ['no-code','youtube',yt,{style:{qr:{enabled:false}}}],
  ['plain','file',null,{style:{qr:{enabled:false},playMark:{enabled:false}}}],
  ['unicode','file','https://example.org/vídeo/南?q=🎥',{local:false}],
  ['long','file','https://example.org/'+'seas/'.repeat(116),{local:false}],
  ['overflow','file','https://example.org/'+'x'.repeat(3100),{local:false}],
  ['overrides','youtube',yt,{style:{player:{controls:false,fullscreen:false,playbackRate:false,
      remotePlayback:false,preload:'none',exclusive:false,pictureInPicture:false,download:false}},
      video:{player:{controls:true,fullscreen:true}}}],
])add(key,source,url,props);
for(const rotate of ['cw','ccw'])for(const poster of [false,true])
  add(rotate+(poster?'-poster':'-empty'),'youtube',yt,{poster,placement:{position:'top',rotate}});

// Additional editable-IDML controls. Keep the original 51 cases intact.
if(args.has('--posters')){
  const extra=new Set(['no-play','no-code','plain','unicode','long','overflow','overrides']);
  const chosen=inputs.filter(({key,resource:r})=>r.poster||r.video.poster||key.startsWith('placement-')||extra.has(key));
  inputs.splice(0,inputs.length,...chosen);
  for(const row of inputs)if(!row.compact&&!row.resource.video.poster)
    row.resource.video.poster={fileId:'lamp.png',format:'png',width:160,height:90};
  add('size-40','file','https://example.org/'.padEnd(2953,'x'),
    {local:false,poster:true,style:{qr:{errorCorrection:'L'}}});
  assert.equal(inputs.length,28);
}

if(args.has('--inputs')){
  for(const row of inputs)console.log(JSON.stringify(row));
}else{
  const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
  const get=key=>import(pathToFileURL(require.resolve(key)));
  const p=await get('postext'),shaping=await get('postext/shaping'),bundle=await get('postext/bundle');
  const host=p.activeEngineKind();
  assert.equal(host,process.env.POSTEXT_ENGINE);
  const missing=new Set();
  await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
  const bytes=readFileSync(inlineFace);
  for(const family of families)for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,bytes);
  const samples=args.has('--smoke')?2:101;
  for(const row of inputs){
    const {key,config,markdown,compact}=row;
    const resource=compact?bundle.resourceFromSpec(row.resource):row.resource;
    const solve=()=>p.buildDocument({markdown,resources:[resource]},config);
    const doc=await solve();
    const figures=doc.pages.flatMap(page=>[...(page.floats??[]),...page.columns.flatMap(c=>c.blocks)]
      .filter(f=>f.type==='resource').map(f=>({page:page.index,block:f})));
    assert.equal(figures.length,1,key);
    const {page,block}=figures[0],rb=block.resourceBlock,video=rb.video;
    assert(video,key);
    const items=p.pageDisplayList(doc,page).items.filter(item=>item.kind!=='text');
    const record={key,host,samples,pages:doc.pages.length,page,body:rb.bodyRect,box:block.bbox,
      video,items,triangle:video.playMark?p.playMarkTriangle(video.playMark):[],
      runs:video.qr?p.qrModuleRuns(video.qr):[]};
    const compose=[],display=[];
    for(let i=-5;i<samples;i++){
      const a=performance.now(),next=await solve(),b=performance.now();
      const list=p.pageDisplayList(next,page);
      const c=performance.now();
      if(i>=0){compose.push(b-a);display.push(c-b);}
      assert.equal(next.pages.length,doc.pages.length);
      assert.equal(list.items.filter(item=>item.kind!=='text').length,items.length);
    }
    console.log(JSON.stringify({...record,ms:{compose:quantiles(compose),display:quantiles(display)}}));
  }
  assert.deepEqual([...missing],[]);
}
