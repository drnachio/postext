// Compare the line, generated paragraph and final ink of closing marks.
// The samples deliberately cover both sides of the wrap threshold.
import assert from 'node:assert/strict';
import {load,p} from './faces.mjs';
import {callouts as tabs} from './callout-pages.mjs';
import {placed as blocks} from './statement-pages.mjs';
const {placeBodyLine}=await load('paint/displayList/lines');

export function* callouts(sample){
  assert(p.isMathReady(),'use --math for closing marks');
  const base=[...tabs(sample)].at(-1);
  assert.equal(base.key,'tabs/run-in');
  function make(name,body,options={}){
    const config=structuredClone(base.config);
    const card=config.calloutStyles[0];
    const {end='x',mode='runIn',title='',edit='Inside',insert='New '}=options;
    if(!mode)delete card.numbering;
    else card.numbering.placement=mode;
    card.endMark=end;
    if(options.italic)card.body={italic:true};
    if(options.width)config.page.width.value=options.width;
    if(options.height)config.page.height.value=options.height;
    if(options.align)config.bodyText.textAlign=options.align;
    if(options.arabic){
      config.locale='ar';
      config.bodyText.fontFamily='Noto Naskh Arabic';
    }
    if(options.spaced)config.bodyText.paragraphSpacing={value:7,unit:'pt'};
    if(name==='code')config.codeStyle={fontFamily:'Open Sans'};
    config.calloutStyles.push({...card,id:'plain',numbering:undefined,endMark:undefined});
    const attrs='type="card"'+(title?' title="'+title+'"':'');
    const box=':::callout{'+attrs+'}\n'+body+(body?'\n':'')+':::';
    const markdown=options.arabic?box:'Marée.\n\n'+box+'\n\nAfter.';
    const start=markdown.indexOf(edit);
    assert(start>=0,name);
    return {...sample({key:'closing/'+name,config,markdown,resources:[]},start,insert),
      inspectClosing:true};
  }
  const short='- Inside.\n- Next.';
  if(process.argv.includes('--closing-direction')){
    // A paragraph can use RTL without reversing a Latin-only line.
    // Keep uniform lines, reordered runs and an isolated last mark
    // separate. The same editing probe runs against every case.
    for(const direction of ['ltr','rtl']){
      const test=(key,text,options={})=>{
        const row=make(direction+'-'+key,text,options);
        row.config.direction=direction;
        return row;
      };
      for(const align of ['left','right','start','end','center','justify']){
        yield test(align,'Inside.',{mode:null,align});
        yield test(align+'-numbered','Inside.',{align});
      }
      yield test('title','Inside.',{mode:'title',title:'Plan A',align:'start'});
      yield test('list',short,{mode:null,align:'start'});
      yield test('quote','> Inside.',{mode:null,align:'start'});
      yield test('italic','*Inside.*',{mode:null,align:'start'});
      yield test('square','Inside.',{mode:null,end:'□',align:'start'});
      yield test('no-mark','Inside.',{mode:null,end:'',align:'start'});
      for(const width of [88,100,106,120,145,164]){
        yield test('width-'+width,'Inside.',{mode:null,width,align:'start'});
      }
      const ar={mode:null,arabic:true,end:'س',edit:'البيت',insert:'كل ',align:'start'};
      yield test('arabic','في البيت.',ar);
      yield test('latin-end','في البيت.',{...ar,end:'x'});
      yield test('number','12 البيت.',ar);
      yield test('number-end','البيت 12',{...ar,end:'x'});
      yield test('mixed','البيت 12 البيت.',ar);
      yield test('mixed-end','البيت 12 البيت.',{...ar,end:'x'});
      yield test('single','البيت',{...ar,width:82});
      yield test('multi','البيت في المدينة.',{...ar,width:95});
    }
    return;
  }
  const math='$$\na+1\n$$';
  const empty={edit:'Marée',insert:'New.\n\n'};
  for(const [key,body] of [['prose','Inside.'],['list',short],['quote','> Inside.']]){
    yield make(key,body);
    yield make(key+'-roman',body,{italic:true});
    yield make(key+'-plain',body,{mode:null});
    yield make(key+'-title',body,{mode:'title',title:'Harbour'});
    yield make(key+'-note',body,{title:'Harbour',italic:true});
    yield make(key+'-math',body,{end:'□'});
  }
  for(const width of [125,136,142,146,148,150,155,158,160,169]){
    yield make('wrap-'+width,'Inside.',{width});
  }
  yield make('edit-wrap','Inside.',{width:147,insert:'A '});
  yield make('change-host',short,{edit:'Next.',insert:'Next.\n\n'});
  yield make('task','- [ ] Inside.\n- [x] Next.');
  yield make('ordered','1. Inside.\n2. Next.');
  yield make('long',Array.from({length:11},(_,i)=>'- Inside '+i+'.').join('\n'),{height:158});
  yield make('emphasis','*Inside.*',{italic:true});
  yield make('strong','**Inside.**');
  yield make('literal','Inside x');
  yield make('word','Inside.',{end:'end'});
  yield make('phrase','Inside.',{end:'Done here'});
  yield make('spaced','Inside.\n\nNext.',{spaced:true});
  for(const align of ['center','right','justify']){
    yield make(align,'Inside.',{align});
    yield make(align+'-new-line','Inside.',{width:145,align});
  }
  yield make('rtl','في البيت.',{mode:null,arabic:true,end:'س',edit:'البيت',insert:'كل '});
  yield make('bidi','عند 12 بيتا.',{mode:null,arabic:true,end:'س',edit:'بيتا',insert:'آخر '});
  yield make('nested',':::callout{type="plain"}\nInside.\n:::');
  yield make('nested-both',':::callout{type="card"}\nInside.\n:::');
  yield make('heading','## Inside');
  yield make('heading-after','Inside.\n\n## Next');
  yield make('empty','',empty);
  yield make('empty-plain','',{...empty,mode:null});
  yield make('empty-title','',{...empty,mode:'title',title:'Note'});
  yield make('skip','Inside.\n\n:::space{lines=2}');
  yield make('table','| A | B |\n| --- | --- |\n| Inside | Two |');
  yield make('code','~~~js\nconst Inside = 1;\n~~~');
  yield make('formula',math,empty);
  yield make('formula-tag',math,{...empty,end:'□'});
  yield make('formula-number','$$\na+1\\tag{3}\n$$',{...empty,end:'□'});
  yield make('black','Inside.',{end:'∎'});
  yield make('square-new-line','Inside.',{width:142,end:'□'});
  yield make('unchanged',short,{end:''});
}

const marks=new Set(['x','end','here','س','\ufffc']);
export function placed(doc){
  const view=blocks(doc),tips=[];
  for(const p of doc.pages)for(const col of p.columns)for(const b of col.blocks){
    if(!['paragraph','listItem','blockquote','heading'].includes(b.type)||b.hidden)continue;
    for(const l of b.lines){
      const token=l.text.trimEnd().split(/\s+/u).at(-1);
      if(!marks.has(token)){tips.push(null);continue;}
      const runs=placeBodyLine(l,b,false,undefined).line.runs;
      const run=runs.findLast(r=>r.text===token&&r.textStart+token.length===l.text.length);
      assert(run,l.text);
      tips.push([token,run.x,run.width,run.fontString.startsWith('italic ')]);
    }
  }
  assert.equal(tips.length,view.rows.reduce((n,r)=>n+r.lines.length,0));
  return {...view,tips};
}
