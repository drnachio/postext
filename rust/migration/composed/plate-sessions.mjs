// Emit each picture with the same bytes, font and crop through both
// retained bindings. Keep the document geometry for independent readers.
import {strict as assert} from 'node:assert';
import {readFileSync,mkdirSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join,resolve} from 'node:path';
import {inlineFace,families} from './inline-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasm,addon,dir]=process.argv.slice(2);
const library={wasm:await SessionLibrary.fromWasm(readFileSync(wasm)),node:new SessionLibrary(require(resolve(addon)))};
const bytes=readFileSync(inlineFace);
const lamp=readFileSync('packages/postext-idml/corpus/pictures/lamp.png');
const data=readFileSync(new URL('./reflow.json',import.meta.url),'utf8');
const source=Buffer.from('Amanecer.\n\n::resource{id="lamp"}\n\nEl museo.');
const areas=['content','trim','bleed'];
const bands=process.argv.includes('--bands');
const expanded=['trim-color','bleed-color','content-color','trim-plain','bleed-note','trim-above'];
function preset(kind,variant) {
  const {config}=JSON.parse(data);
  config.page.height.value=224;
  config.page.cutLines={enabled:true,bleed:{value:3,unit:'mm'}};
  const turn=['cw','ccw'].includes(kind);
  if(kind==='upright')config.layout.writingMode='vertical-rl';
  const placement=turn?{rotate:kind}:{};
  const defaultPlacement=areas.includes(kind)?{plate:kind}:{};
  config.resourceTypes=[{id:'art',name:'Imagen',numberingTemplate:'{n}',captionPrefix:'Lám. {n}',defaultPlacement}];
  config.captionStyle={fontFamily:'Lora',fontSize:{value:9,unit:'pt'},gap:{value:3,unit:'pt'},
    lineHeight:{value:12,unit:'pt'},note:{fontSize:{value:8,unit:'pt'},lineHeight:{value:10,unit:'pt'},
      gap:{value:2,unit:'pt'}}};
  const resource={id:'lamp',kind:'bitmap',typeId:'art',altText:'Lámpara al amanecer',caption:'Luz.',note:'Museo.',
    crop:{x:0.1,y:0.2,width:0.8,height:0.5},bitmap:{fileId:'lamp.png',width:200,height:240,format:'png'},placement};
  if(variant){
    config.resourceTypes[0].captionPrefix='Lám.';
    if(variant==='color'){
      Object.assign(config.captionStyle,{backgroundEnabled:true,padding:{value:3,unit:'pt'},
        background:{model:'hex',hex:'#eeddcc'}});
    }else if(variant==='above'){
      config.captionStyle.position='above';
    }else{
      config.resourceTypes[0].captionPrefix='';
      config.resourceTypes[0].numberingTemplate='';
      delete resource.caption;
      if(variant==='plain')delete resource.note;
    }
  }
  return Buffer.from(JSON.stringify({version:1,id:'light',name:'Light',locale:'es',configVersion:29,
    markdown:'one.md',config,resources:[resource]}));
}

mkdirSync(dir);
for(const [host,lib] of Object.entries(library)){
  const folder=join(dir,host);
  mkdirSync(folder);
  const stats={};
  for(const key of bands?[...areas,...expanded]:[...areas,'cw','ccw','upright']){
    const [kind,variant]=key.split('-');
    const s=lib.session();
    try{
      const path=join(folder,key);
      mkdirSync(path);
      for(const family of families)s.registerFont(bytes,{family});
      s.openProject([['preset.json',preset(kind,variant)],['lamp.png',lamp],['one.md',source]]);
      const result=s.compose();
      const {location:[page,index]}=s.target('lamp',true);
      const sheet=s.page(page,false,true);
      const fragment=sheet.fragments[index];
      const plate=sheet.design.plate;
      if(areas.includes(kind)){
        assert.equal(plate.area,kind);
        assert.equal(plate.fragment,index);
        assert.deepEqual(plate.image,fragment.object);
        if(kind!=='content')assert.deepEqual(plate.image.bounds,sheet[kind]);
      }else assert.equal(plate,undefined);
      assert.equal(fragment.object.alt,'Lámpara al amanecer');
      const issues={};
      const save=(file,data)=>{
        writeFileSync(join(path,file),data,{flag:'wx'});
        if(host==='node')assert.ok(Buffer.from(data).equals(readFileSync(join(dir,'wasm',key,file))),key+'/'+file);
      };
      const fixed=[['fixed.docx','docx-facsimile',{}], ['book.idml','idml',{}]];
      const before=JSON.stringify(sheet);
      const files=bands?fixed:[
        ['ua1.pdf','pdf',{embedFonts:true,pdf:{conformance:['pdfa-2u','pdfua-1'],viewerActions:false}}],
        ['ua2.pdf','pdf',{embedFonts:true,pdf:{conformance:['pdfa-4','pdfua-2'],viewerActions:false}}],
        ['print.pdf','pdf',{embedFonts:true}],
        ...fixed, ['fixed.epub','epub-fixed',{}],
        ['art.svg','svg',{page}],...[72,144,288].map(dpi=>[dpi+'.png','png',{page,dpi}])
      ];
      for(const [file,format,options] of files){
        const bin=s.export(format,options);
        assert.ok(bin.byteLength>0);
        issues[file]=s.exportDiagnostics().map(d=>d.code);
        save(file,bin);
      }
      save('sheet.json',JSON.stringify({result,page,index,sheet,issues},null,2)+'\n');
      if(bands){
        if(['bleed','trim-color','trim-plain'].includes(key)){
          const times={};
          for(const [file,format,options] of fixed){
            const samples=[];
            const expected=readFileSync(join(path,file));
            for(let i=0;i<106;i++){
              const t=performance.now();
              const bin=s.export(format,options);
              const elapsed=performance.now()-t;
              assert.ok(Buffer.from(bin).equals(expected));
              if(i>=5)samples.push(+elapsed.toFixed(6));
            }
            times[format]=samples.sort((a,b)=>a-b);
          }
          stats[key]=times;
        }
        assert.equal(JSON.stringify(s.page(page,false,true)),before);
        const changed=s.edit({chapter:0,start:0,end:8,unit:'utf8',text:'Sale el sol'});
        const [p,i]=s.target('lamp',true).location;
        const revised=s.page(p,false,true);
        assert.equal(changed.pages,result.pages);
        assert.deepEqual(revised.design.plate,plate);
        for(const [file,format,options] of fixed)save('edited-'+file,s.export(format,options));
        save('edited-sheet.json',JSON.stringify({result:changed,page:p,index:i,sheet:revised},null,2)+'\n');
      }
      console.log(host,key,page,'of',result.pages);
    }finally{s.close();}
  }
  if(bands)writeFileSync(join(dir,host+'.json'),JSON.stringify(stats,null,2)+'\n',{flag:'wx'});
}
