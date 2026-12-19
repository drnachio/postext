// Compare complete public preflight records including geometry and source.
import { readFileSync } from 'node:fs';
const mm=value=>({value,unit:'mm'}),pt=value=>({value,unit:'pt'});
const single={layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]}};
const words='First and **second** words.\n\nLast.';
const page='First and **second** words.\n\n:::pagebreak\n\nLast.';
const border=(n,margin=8)=>({page:{margins:{top:mm(n),left:mm(n)}},print:{preflight:{minOfficeMargin:mm(margin)}}});
const cyan={hex:'#0080b2',model:'hex'};
const heavy={hex:'#101312',model:'cmyk',cmyk:{c:90,m:70,y:80,k:100}};
const alternative={c:9,m:50,y:100,k:0};
const spot=(name,finish)=>({hex:'#ff9619',model:'spot',spot:{name,cmyk:alternative,tint:80,...(finish?{finish:{kind:finish}}:{})}});
const small=(color=cyan,print={},size=8,base=single)=>({...base,bodyText:{fontSize:pt(size),color,hyphenation:{enabled:false}},print:{standard:'pdfx4',...print}});
const picture={id:'pic',typeId:'figure',kind:'bitmap',createdAt:0,updatedAt:0,bitmap:{fileId:'pic.jpg',format:'jpeg',width:600,height:400},placement:{position:'here'}};
const image='::resource{id="pic"}';
const photo=(dpi=300,print={})=>({...single,page:{dpi,width:mm(150),height:mm(200),margins:{top:mm(15),bottom:mm(15),left:mm(15),right:mm(15)}},print});
const cases=[
  ['simple',words,single],['default',words,{}],['page',page,{}],
  ['off',words,small(heavy,{preflight:{enabled:false}})],
  ['safe',words,{...single,...border(2)}],['edge',page,{...single,...border(5)}],
  ['office',page,{...single,...border(6)}],['office-running',page,border(2,30)],
  ['small',page,small()],['medium',words,small(cyan,{},9)],['spot',words,small(spot('Orange'))],
  ['overprint',words,small({hex:'#ffffff',model:'hex',overprint:true})],
  ['rich',words,small(heavy,{inkLimit:170})],['rich-off',words,small(heavy,{inkLimit:170,black:{richBlack:false}})],
  ['ink-limit',words,small(heavy,{inkLimit:339.5})],
  ['neutral',words,small({hex:'#333333'})],
  ['tint',words,small(spot('Gold'),{inks:[{name:'Gold',output:'process'}]})],
  ['varnish',words,small(spot('Gloss','varnish'))],
  ['white',words,small(spot('Opaque','white'))],
  ['aliases',words,small(spot('Gold'),{inks:[{name:'Metal',aliases:['GOLD'],pdfName:'Gold foil',finish:{kind:'metallic'}}]})],
  ...['Cyan','None','Ink\tname','銀'.repeat(46)].map((s,i)=>['name'+i,words,small(spot(s))]),
  ...[heavy,cyan,spot('Orange')].flatMap((color,i)=>[false,true].map(transform=>['plates-'+i+'-'+transform,words,small(color,{plates:{inks:['Black','Orange Peel','Cyan']}}),{transform}])),
  ['press',page,small(cyan,{inkLimit:110}),{transform:true}],
  ['column-rule',words,{layout:{columnRule:{enabled:true,lineWidth:pt(.1),color:cyan}}}],
  ['photo',image,photo(150),{picture}],
  ['critical',image,photo(150,{preflight:{criticalImageResolution:200}}),{picture}],
  ['match',image,photo(),{picture,actual:[601,400]}],
  ['mismatch',image+'\n\n'+image,photo(300,{standard:'pdfx1a'}),{picture,actual:[300,200],space:'rgb'}],
  ['larger',image,photo(300,{standard:'pdfx4',convertImages:false}),{picture,actual:[900,600],space:'rgb'}],
  ['clipped',image,photo(300,{preflight:{minImageResolution:120}}),{picture,actual:[152,96]}],
  ['long',Array.from({length:100},()=>words).join('\n\n:::pagebreak\n\n'),small(heavy,{inkLimit:200})],
];
const normal=v=>JSON.parse(JSON.stringify(v,(_key,x)=>typeof x==='number'?Math.round(x*1e5)/1e5:x));
export function run(p,bench){
  const n=101,quantile=(a,p)=>a[Math.ceil(a.length*p)-1],measurements=[];
  const transform=p.outputTransform(p.parseIccProfile(readFileSync(new URL('../../packages/postext/icc/fogra39.icc',import.meta.url))));
  for(const [id,markdown,config,input={}] of cases){
    const resources=input.picture?[picture]:[];
    const doc=p.buildDocument({markdown,resources},config);
    const options={resources,transform:input.transform?transform:undefined,imageSize:()=>input.actual?{width:input.actual[0],height:input.actual[1]}:undefined,imageColor:()=>input.space};
    const check=()=>p.preflightDocument(doc,options);
    if(!bench){
      const issues=check(),images=p.placedImageResolutions(doc,options);
      console.log(JSON.stringify({id,markdown,config,input,reference:normal({issues,images})}));
      continue;
    }
    const elapsed=[];
    for(let i=0;i<5;i++)check();
    for(let i=0;i<n;i++){
      const start=performance.now();
      const out=check();
      elapsed.push(performance.now()-start);
      if(!out)throw Error(id);
    }
    elapsed.sort((a,b)=>a-b);
    measurements.push({id,pages:doc.pages.length,issues:check().length,p50:quantile(elapsed,.5),p95:quantile(elapsed,.95),p99:quantile(elapsed,.99)});
  }
  if(bench)console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,n,unit:'ms',warmup:5,measurements},null,2));
}
