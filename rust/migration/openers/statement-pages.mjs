// Check the complete box and its children when a run-in cannot
// attach to ordinary prose. Offsets in the host are UTF-16.
import assert from 'node:assert/strict';
import {callouts as frames,placed as boxes} from './callout-pages.mjs';

export function* callouts(sample){
  const base=[...frames(sample)].at(-1);
  assert.equal(base.key,'tabs/run-in');
  const short='- Inside.\n- Next.';
  function make(name,body,options={}){
    const config=structuredClone(base.config);
    const card=config.calloutStyles[0];
    if(name==='code')config.codeStyle={fontFamily:'Open Sans'};
    Object.assign(card.numbering,options.numbering??{});
    Object.assign(card,options.style??{});
    config.calloutStyles.push({...card,id:'plain',numbering:undefined});
    if(options.width)config.page.width.value=options.width;
    if(options.height)config.page.height.value=options.height;
    const caption=options.title??'The coast';
    const title=caption?' title="'+caption+'"':'';
    const attrs='type="card" id="route"'+title;
    const text=':::callout{'+attrs+'}\n'+body+(body?'\n':'')+':::';
    const markdown='Marée.\n\n'+text+'\n\nAfter.';
    const target=options.target??(caption?'coast':'Inside');
    const start=markdown.indexOf(target);
    assert(start>=0,target);
    return {...sample({key:'statements/'+name,config,markdown,resources:[]},start,options.insert??'New '),
      inspectStatements:true};
  }
  yield make('prose','Inside.');
  yield make('strong','**Inside.**');
  yield make('quote','> Inside.');
  yield make('title',short,{numbering:{placement:'title'}});
  yield make('plain',short);
  yield make('ordered','1. Inside.\n2. Next.');
  yield make('list-body',short,{target:'Inside'});
  yield make('prefix',short,{target:'Marée',insert:'An earlier line.\n\n'});
  yield make('keep',short,{style:{keepTogether:true}});
  yield make('no-title',short,{title:''});
  yield make('label',short,{numbering:{counter:false,label:'a',suffix:''}});
  yield make('marker','- -\n- a',{numbering:{counter:false,label:'-',suffix:'-'}});
  yield make('suffix',short,{numbering:{suffix:'!'}});
  yield make('without-stop',short,{numbering:{suffix:''}});
  yield make('roman',short,{numbering:{counterFormat:'upper-roman',bold:false}});
  yield make('italic',short,{numbering:{italic:true}});
  yield make('italic-body',short,{style:{body:{italic:true}}});
  yield make('end',short,{style:{endMark:'x'}});
  yield make('wrap',short,{width:176,title:'The coast and the sea beyond the bay'});
  yield make('before',':::space{lines=2}\n\nInside.');
  yield make('nested',':::callout{type="plain" title="Inside"}\nBody.\n:::');
  yield make('counted',':::callout{type="card" title="Inside"}\n'+short+'\n:::');
  yield make('table','| A | B |\n| --- | --- |\n| Inside | Two |');
  yield make('code','~~~js\nconst a = 1;\n~~~');
  yield make('heading','## Inside\n\nProse.');
  yield make('empty','');
  yield make('formula','$$\nx+1\n$$');
  yield make('task','- [ ] Inside.\n- [x] Next.');
  yield make('split',Array.from({length:12},(_,i)=>'- Stop '+(i+1)+'.').join('\n'),
    {height:158,style:{keepTogether:false,repeatTitle:true,continuedSuffix:'(continued)'}});
  yield make('join-list',short,{target:'- Inside',insert:'Prose first.\n\n'});
  yield make('split-prose','Inside.',{target:'Inside',insert:'- '});
}

export function placed(doc){
  const rows=[];
  for(const p of doc.pages)for(const col of p.columns)for(const b of col.blocks){
    if(!['paragraph','listItem','blockquote','heading'].includes(b.type) || b.hidden)continue;
    const generated=b.sourceStart===b.sourceEnd && !!b.statementEdges?.lead;
    const lines=b.lines.map(l=>({text:l.text,source:[l.sourceStart,l.sourceEnd],baseline:l.baseline,frame:l.bbox}));
    rows.push({page:p.index,column:col.index,index:b.contentIndex,kind:b.type,generated,
      marker:b.bulletBox?(b.bulletBox.checked?'☑':'☐'):b.bulletText??null,lines});
  }
  return {...boxes(doc),rows,warnings:(doc.warnings??[]).map(w=>w.code??String(w))};
}
