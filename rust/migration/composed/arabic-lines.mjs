// Compare the text the reader sees with the source, the exchange box,
// positioned glyphs and cursor geometry. The family labels in the
// pattern controls refer to the same face on both sides.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const start=performance.now();
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
const hb=await shaping.loadHarfBuzz(),faces=new Map();
const named=JSON.parse(readFileSync(new URL('named-faces.json',import.meta.url))).faces;
const cache=process.argv[2];
const labels=['Noto Naskh Arabic','Aref Ruqaa','Ruqʿa','Diwani','Dīwānī','Nastaʿlīq',"Nasta'liq"];
const face=(family,data)=>{
  assert(shaping.noteMeasuredFace(family,400,'normal',data));
  faces.set(family,hb.openFont(data,data));
};
const file=path=>readFileSync(new URL(path,root));
const latin=file('packages/postext-cli/fonts/EBGaramond-400.ttf');
const plex=file('packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf');
const font=named.find(f=>f.family===labels[0]&&f.weight===400&&f.style==='normal');
const naskh=readFileSync(join(cache,font.file));
assert.equal(createHash('sha256').update(naskh).digest('hex'),font.sha256);
face('Open Sans',file('packages/postext-cli/fonts/OpenSans-400.ttf'));
face('EB Garamond',latin);
face('Atlas substitution',latin);
face('Plex Arabic',plex);
for(const label of labels)face(label,naskh);

const first='فارينيا بلدٌ في جنوب القارة، تحدّها أوستيليا من الشمال وبرونافيا من الشرق. يطلّ';
const grey='الرمادية، وهي أخفض وأكثر استدارة. وبين السلسلتين تمتدّ هضبة أورمو على ارتفاع ٦٠٠';
const prose='يعود المسافر إلى بيته في المساء تتبعه الطيور عبر السهول الواسعة بين التلال البعيدة.';
const px=value=>({value,unit:'px'});
const inputs=[];
function add(key,markdown,width,family,body={},locale='ar',measure=false){
  const m=px(20);
  const config={locale,direction:'rtl',layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},
    page:{width:px(width+40),height:px(740),margins:{top:m,left:m,right:m,bottom:m}},
    bodyText:{fontFamily:family,fontSize:px(25),lineHeight:px(42),firstLineIndent:px(0),textAlign:'justify',
      optimalLineBreaking:false,hyphenation:{enabled:false},...body}};
  inputs.push({key,markdown,config,measure});
}
for(const [id,family] of [['alias','Atlas substitution'],['named',labels[0]],['plex','Plex Arabic']]){
  for (const [name,text,measure] of [['first',first,476.96850393700794],['grey',grey,501.96850393700794]]){
    const prefix=id+'-'+name;
    add(prefix,text,measure,family,{},'ar',true);
    for(const max of [0,.25,.4999,.5,.6,.75,1,1.25,2,-1]){
      add(prefix+'-'+max,text,measure,family,{kashidaMaxLength:max});
    }
    for(const [opt,style] of [
      ['off',{kashida:'none'}],['auto',{kashida:'auto'}],['invalid',{kashida:'other'}],
      ['naskh',{kashidaPatterns:'naskh'}],['simple',{kashidaPatterns:'simple'}],
      ['nastaliq',{kashidaPatterns:'nastaliq'}],['zero',{kashidaPerWord:0}],
      ['two',{kashidaPerWord:2}],['decimal',{kashidaPerWord:1.9}],
      ['best',{optimalLineBreaking:true}],['ragged',{textAlign:'right'}],
      ['center',{textAlign:'center'}],['track',{tracking:.04}],
    ])add(prefix+'-'+opt,text,measure,family,style);
  }
  for(const locale of ['ar-EG','az-Arab','fa','ur','pa-PK','ks-Aran','ar-Latn','en','he','az']){
    for(const force of [false,true])add(id+'-'+locale+'-'+force,first,476.96850393700794,family,force?{kashida:'auto'}:{},locale);
  }
  for(const [locale,language] of [['ar','en'],['en','ar'],['en','ur'],['ur','en']]){
    add(id+'-'+locale+'-text-'+language,first,476.96850393700794,family,{language},locale);
  }
  for(const [key,text] of [['plain',prose],['marks','بَلَدٌ مُتَنَوِّعٌ '+prose],
      ['typed','تعـود الطيور '+prose],['tatweel-mark','تعـُود الطيور '+prose],
      ['mixed','كتاب ABC 2026 '+prose],['punctuation','يقول، «نعم!» '+prose]]){
    for(const width of [183,296,380])add(id+'-'+key+'-'+width,text,width,family,{},'ar',key==='plain'&&width===296);
  }
}
for(const [i,family]of labels.entries())for(const kashidaPatterns of ['auto','simple','naskh','nastaliq','unknown']){
  add('font-'+i+'-'+kashidaPatterns,prose,296,family,{kashidaPatterns});
}

// Separate publication-direction controls. Check the tie as well as a
// point just inside each of the two runs sharing a physical coordinate.
if(process.argv.includes('--edges')){
  inputs.length=0;
  const mixed=['كتاب ABC 2026 يعود المسافر','ABC كتاب المسافر 2026 ABC',
    'قراءة XYZ عودة ABC نهاية','Book حسن 2026 علي comes home',
    '123 ABC كتاب ٤٥٦','كتاب (ABC) جديد','ABC كتاب ABC','كتاب ABC'];
  for(const [id,family] of [['named',labels[0]],['plex','Plex Arabic']]){
    for(const direction of ['rtl','ltr'])for(const [i,text] of mixed.entries()){
      for(const width of [183,296,380,652]){
        const key=[id,direction,i,width].join('-');
        add(key,text,width,family);
        const row=inputs.at(-1);
        row.edges=true;
        row.config.direction=direction;
      }
    }
  }
}

// The last sentence is from the second paragraph on the Arabic
// relief sheet. Preserve its opening indent and its real line width.
// A break in an entirely different sentence used to change the ink
// of the first words in this paragraph.
if(process.argv.includes('--divisions')){
  inputs.length=0;
  const rivers='تنبع الأنهار من الجبال وتنحدر إلى البحر. يجري نهر سيلا نحو الغرب ويصبّ عند كالفيرا، وينحدر نهر دونا القصير السريع نحو الجنوب، أمّا نهر ميريل، وهو أطولها، فيعبر بحيرة أورمو ويصبّ في خليج سورا. ويدلّ الخط أ–ب على المقطع المرسوم في اللوحة ٣.';
  const joint='فيعبر بحيرة أورمو ويصبّ في خليج سورا. ويدلّ الخط أ–ب على المقطع المرسوم في اللوحة ٣.';
  const measure=502.14566929133866;
  for(const [id,family] of [['named',labels[0]],['plex','Plex Arabic']]){
    for(const [name,style] of [
      ['rivers',{}],['off',{kashida:'none'}],['no-dashes',{breakAfterDashes:false}],
      ['ragged',{textAlign:'right'}],['best',{optimalLineBreaking:true}],
      ['em',{kashidaMaxLength:1}],['two',{kashidaPerWord:2}],['simple',{kashidaPatterns:'simple'}],
    ]){
      add(id+'-'+name,rivers,measure,family,{firstLineIndent:px(25),...style},'ar',name==='rivers'||name==='off');
    }
    for(const [key,mark] of [['en','أ–ب'],['em','أ—ب'],['hyphen','أ-ب'],['number','١–٢'],
        ['between','أ ب'],['join','ب–ت'],['word','المسافر–العودة']]){
      for(const [option,style] of [['normal',{}],['off',{kashida:'none'}],
          ['blocked',{breakAfterDashes:false}],['best',{optimalLineBreaking:true}]]){
        for(const [i,w] of [255,338,497,measure,520].entries()){
          add([id,key,option,i].join('-'),joint.replace('أ–ب',mark),w,family,style);
        }
      }
    }
  }
  for(const row of inputs)row.divisions=true;
}

if(process.argv.includes('--punctuation')){
  const {series}=await import('./script-context.mjs');
  series(p,add,inputs,labels[0],process.argv.includes('--smoke'));
  inputs.length=0;
}
const neighbours=process.argv.includes('--neighbours');
const cells=process.argv.includes('--cells');
const rules=process.argv.includes('--piece-rules');
const tracked=process.argv.includes('--with-tracking');
if(tracked)assert(rules,'The tracking check uses --piece-rules');
const pieces=rules||process.argv.includes('--pieces');
const contexts=pieces||cells||neighbours||process.argv.includes('--contexts')?await import('./script-context.mjs'):undefined;
if(contexts){
  inputs.length=0;
  if(pieces){
    (rules?contexts.rules:contexts.pieces)(add,inputs,labels[0]);
  }else if(cells){
    const han='Han controls';
    face(han,file('packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-language.ttf'));
    contexts.cells(add,inputs,labels[0],han);
  }else{
    (neighbours?contexts.neighbours:contexts.cases)(add,inputs,labels[0]);
  }
}

function inspect(doc,row){
  const words=[],ranges=[],ink=[],spacing=[],glyphs=[],origins=[],owners=[],stops=[],hits=[],highlights=[];
  const printed=p.documentDisplayList(doc).flatMap(page=>page.items.filter(i=>i.kind==='text'&&i.role==='body').flatMap(i=>i.lines));
  const font=faces.get(row.config.bodyText.fontFamily);
  const scale=row.config.bodyText.fontSize.value/font.upem;
  const levels=[],scripts=[];
  for(const block of doc.blocks)for(const l of block.lines){
    const index=words.length;
    const paint=printed[index],box=l.bbox;
    words.push(l.text);
    ranges.push([l.sourceStart,l.sourceEnd]);
    ink.push([box.x,box.y,box.width,box.height,l.baseline]);
    spacing.push([l.justifiedSpaceRatio??null,l.raggedSpaceRatio??null]);
    const added=[];
    let length=0;
    for(const s of l.segments??[]){
      for(const at of s.kashida??[])added.push(length+at);
      length+=s.text.length;
    }
    const offset=i=>l.sourceStart+i-added.filter(k=>k<i).length;
    const inserted=pieces&&l.hyphenated&&!l.hardHyphen&&l.text.length===l.sourceEnd-l.sourceStart+1;
    if(inserted)assert.equal(l.text,row.markdown.slice(l.sourceStart,l.sourceEnd)+'-',row.key);
    const original=inserted?i=>Math.min(l.sourceEnd,offset(i)):offset;
    const painted=paint.text.split('').filter((_,at)=>!added.includes(at)).join('');
    // The plain breaker can retain one consumed word separator in
    // the exchange string after the last painted segment.
    const extra=pieces&&l.text===painted+' '&&row.markdown[l.sourceEnd]===' ';
    assert.equal(painted+(extra?' ':''),l.text,row.key);
    for(const run of [...paint.runs].sort((a,b)=>a.x-b.x)){
      if(run.space||!run.text.trim())continue;
      const sc=contexts?.locate(l,run);
      const shaped=hb.shape(font,run.text,{direction:run.rtl?'rtl':'ltr',...(sc?.script?{script:sc.script}:{})});
      const ends=[...new Set(shaped.map(g=>g.cluster))].sort((a,b)=>a-b).concat(run.text.length);
      // Keep the original raw advances independently reproducible.
      // These short tightened runs have a single glyph per character.
      const tracking=tracked?(run.tracking??0):0;
      if(tracking){
        assert(!run.rtl&&/^[A-Za-z0-9.-]+$/.test(run.text),row.key);
        assert.equal(shaped.length,run.text.length);
        assert(shaped.every((g,i)=>g.cluster===i),row.key);
      }
      let x=run.x;
      for(const g of shaped){
        const a=run.textStart+g.cluster,b=run.textStart+ends[ends.indexOf(g.cluster)+1];
        if(sc){levels.push(sc.level);scripts.push(sc.script??null);}
        glyphs.push([index,g.gid]);
        owners.push([original(a),original(b)]);
        origins.push([x+g.xOffset*scale,paint.baseline-g.yOffset*scale]);
        x+=g.xAdvance*scale+tracking;
      }
      if(tracking)assert(Math.abs(x-run.x-run.width)<1e-7,row.key);
    }
  }
  assert.equal(printed.length,words.length,row.key);
  for(const match of row.markdown.matchAll(/\S+/gu)){
    const start=match.index,end=start+match[0].length;
    for(const [at,affinity]of [[start,'downstream'],[end,'upstream']]){
      const c=p.caretRect(doc,at,{affinity});
      if(!c){stops.push(null);hits.push(null);continue;}
      const x=(c.from.x+c.to.x)/2,y=(c.from.y+c.to.y)/2;
      stops.push([x,y]);
      hits.push(p.caretAt(doc,c.pageIndex,x,y)?.offset??null);
    }
    highlights.push(p.rangeRects(doc,{start,end}).map(({rect:r})=>[r.x,r.y,r.width,r.height]));
  }
  const record={words,ranges,ink,spacing,glyphs,owners,origins,stops,hits,highlights};
  if(row.context){
    record.levels=levels;
    row.scripts=scripts;
  }
  if(row.divisions){
    record.breaks=doc.blocks.flatMap(b=>b.lines.map(l=>[l.hyphenated,l.hardHyphen===true]));
  }
  if(row.edges){
    record.sides=stops.map(([x,y])=>[-1e-5,1e-5].map(dx=>p.caretAt(doc,0,x+dx,y)?.offset??null));
  }
  return record;
}
const cold=process.argv.includes('--cold');
for(const row of inputs){
  if(cold&&row.key!==(contexts?'naskh-context-atlas':'named-first'))continue;
  const build=()=>p.buildDocument({markdown:row.markdown},row.config);
  const before=performance.now(),firstDoc=build(),after=performance.now();
  if(process.argv.includes('--directions')){
    assert(neighbours||cells||pieces);
    const lines=contexts.directionProof(p,firstDoc,row);
    console.log(JSON.stringify({key:row.key,lines}));
    continue;
  }
  const observed=inspect(firstDoc,row),times=[];
  if(cold)times.push(before-start,after-before);
  if(row.measure&&process.argv.includes('--measure')){
    for(let i=-5;i<101;i++){
      const start=performance.now(),doc=build(),ms=performance.now()-start;
      if(i>=0)times.push(ms);
      if(i===0||i===100)assert.deepEqual(inspect(doc,row),observed);
    }
  }
  const record={...row,observed,times};
  if(times.length===101){
    const hits=[];
    for(const [x,y] of observed.stops)hits.push(()=>p.caretAt(firstDoc,0,x,y)?.offset??null);
    const once=()=>hits.map(lookup=>lookup());
    record.queries=[];
    for(let i=-5;i<101;i++){
      const before=performance.now(),at=once(),duration=performance.now()-before;
      if(i>=0)record.queries.push(duration);
      assert.deepEqual(at,observed.hits);
    }
  }
  console.log(JSON.stringify(record));
}
