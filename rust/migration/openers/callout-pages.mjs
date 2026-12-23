// An independent source for the two complete 1.x composers and the
// native session. No frame or attribute position is an engine input.
import assert from 'node:assert/strict';

const pt=value=>({value,unit:'pt'});
const color=hex=>({hex,model:'hex'});

export function* callouts(sample){
  const face='Open Sans';
  const blue=color('#205095');
  const label={fontFamily:face,fontSize:pt(10),height:pt(16),paddingX:pt(6),
    position:'top-left',color:color('#ffffff'),background:blue};
  const titleStyle={fontFamily:face,fontSize:pt(12),lineHeight:pt(15),gap:pt(3),color:blue};
  const basic={id:'card',titleStyle,placement:'here',marginTop:pt(6),marginBottom:pt(6),
    padding:{left:pt(9),right:pt(9),top:pt(12),bottom:pt(9)}};
  function make(key,opts={}){
    const attrs=opts.attrs??'title="The coast"';
    const text=opts.text??'Inside.';
    const inner=opts.inner??':::callout{type="card" '+attrs+'}\n'+text+'\n:::';
    const markdown=(opts.before??'Marée.\n\n')+inner+'\n\nAfter.';
    const input=opts.at??(attrs.includes('coast')?'coast':'Inside');
    const at=markdown.indexOf(input);
    assert(at>=0,input);
    const config={locale:'en',page:{dpi:72,width:pt(opts.width??400),height:pt(opts.height??480),
      margins:{top:pt(20),bottom:pt(20),left:pt(20),right:pt(20)}},
      header:{elements:[]},footer:{elements:[]},
      bodyText:{fontFamily:face,fontSize:pt(10),lineHeight:pt(12),textAlign:'left',
        firstLineIndent:pt(0),hyphenation:{enabled:false}},
      layout:{layoutType:opts.double?'double':'single'},
      headings:{fontFamily:face,balancing:{enabled:false}},
      calloutStyles:[{...basic,...opts.style},...(opts.styles??[])],...opts.config};
    return {...sample({key:'tabs/'+key,markdown,resources:[],config},at,opts.insert??'New '),
      inspectCallouts:true};
  }
  yield make('title');
  yield make('shift',{at:'Marée',insert:'An earlier line.\n\n'});
  yield make('empty',{attrs:'title=""',style:{title:'Default'}});
  yield make('missing',{attrs:''});
  yield make('default',{attrs:'',style:{title:'Information'}});
  yield make('duplicate',{attrs:'id="same" title="The coast" title="The coast"',at:'Inside'});
  yield make('quotes',{attrs:'title="Before 🦉 coast"',at:'coast'});
  yield make('quoted',{attrs:"title='The coast'"});
  yield make('uppercase',{style:{titleStyle:{...titleStyle,textTransform:'uppercase'}}});
  yield make('ligature',{attrs:'title="Straße coast"',style:{titleStyle:{...titleStyle,textTransform:'uppercase'}}});
  yield make('narrow',{width:180,attrs:'title="Three long walks around the coast and the bay"'});
  yield make('indent',{style:{titleStyle:{...titleStyle,indent:pt(8)}}});
  yield make('tracked',{style:{titleStyle:{...titleStyle,letterSpacing:pt(0.7)}}});
  yield make('span',{double:true,style:{span:'page'}});
  yield make('columns',{double:true});
  yield make('nested',{inner:':::callout{type="card" title="Outer"}\nBody.\n\n:::callout{type="card" title="The coast" label="Plan A"}\nInside.\n:::\n\nMore.\n:::',style:{label}});
  yield make('inherited',{attrs:'title="The coast" label="Plan A"',style:{extends:'main'},styles:[{...basic,id:'main',label}]});
  yield make('no-style',{attrs:'label="Plan A" title="The coast"'});
  yield make('tab-only',{attrs:'label="Plan A"',style:{label},at:'Plan'});
  yield make('tab-empty',{attrs:'label="" title="The coast"',style:{label}});
  yield make('tab-before',{attrs:'label="Plan A" title="The coast"',style:{label},at:'Plan'});
  for(const [suffix,other] of [
    ['left',{}],['right',{position:'top-right',inset:pt(8),offset:pt(5)}],
    ['foot',{position:'bottom-right',inset:pt(4),offset:pt(10)}],
    ['under',{position:'bottom-left',offset:pt(12)}],
    ['joined',{position:'top-end',joined:true}],
    ['joined-foot',{position:'bottom-start',joined:true}],
    ['rule',{rule:{enabled:true,width:pt(1),color:blue}}],
    ['small',{fontSize:pt(8),height:pt(12),paddingX:pt(4)}]
  ])yield make('tab-'+suffix,{attrs:'title="The coast" label="Plan A"',style:{label:{...label,...other}},at:'Plan'});
  yield make('tab-negative',{attrs:'title="The coast" label="Plan A"',style:{label:{...label,offset:pt(-3)}}});
  yield make('tab-inherited',{attrs:'title="The coast" label="Plan A"',style:{label:{position:'top-right'}}});
  yield make('tab-shift',{at:'Marée',insert:'An earlier line.\n\n',attrs:'title="The coast" label="Plan A"',style:{label}});
  yield make('tab-gap',{double:true,attrs:'title="The coast" label="Plan A"',style:{label:{...label,inset:pt(5),offset:pt(9)}}});
  yield make('tab-repeat',{attrs:'title="The coast" label="Plan A" label="Another"',style:{label},at:'Another'});
  yield make('stray',{attrs:'title="At the bend" label="    "',at:'bend',style:{label}});
  const prose=Array.from({length:12},(_,i)=>'Stop '+(i+1)+'.').join('\n\n');
  for(const [name,repeatTitle,continuedSuffix] of [['once',false,''],['repeat',true,'(continued)'],['dot',true,'…']]){
    yield make('split-'+name,{attrs:'title="The coast" label="Part A"',height:156,
      style:{keepTogether:false,repeatTitle,continuedSuffix,label:{...label,offset:pt(6)}},text:prose});
  }
  yield make('statement',{attrs:'id="route" title="The coast"',style:{numbering:{label:'Theorem',placement:'title'}}});
  yield make('run-in',{attrs:'id="route" title="The coast"',style:{numbering:{label:'Lemma',placement:'runIn'}}});
}

export function placed(doc){
  const pages=[],boxes=[];
  for(const page of doc.pages){
    pages.push(page.pageLabel);
    for(const column of page.columns)for(const b of column.blocks){
      if(b.type!=='callout')continue;
      const title=[],labels=[],rules=[];
      for(const e of b.designOverlay?.blocks??[]){
        if(e.kind==='rule')rules.push(e.bbox);
        if(e.kind!=='text')continue;
        const entry={lines:e.lines.map(l=>[l.text,e.bbox.x+l.xOffset,l.baselineY,l.width]),
          source:e.sourceStart==null?null:[e.sourceStart,e.sourceEnd]};
        // Only a label uses the white label style in these fixtures.
        if(e.color.toLowerCase()==='#ffffff')labels.push({...entry,frame:e.bbox});
        else title.push(entry);
      }
      boxes.push({page:page.index,frame:b.bbox,title,labels,rules});
    }
  }
  return {pages,boxes};
}
