// Deliberately small, fully provisioned cases. No drawing or measurement
// stub participates in either original host or either direct composition.
const pt=value=>({value,unit:'pt'});
const color=hex=>({hex,model:'hex'});
const pos=(width='fill',height='auto',x=0,y=0,to='container',edge='top-left')=>({
  anchor:{to,edge},size:{width,height},offset:{x:pt(x),y:pt(y)}
});
function text(id,content,placement,size=14,other={}){
  return {kind:'text',id,content,placement,fontFamily:'Open Sans',fontSize:pt(size),
    fontWeight:400,lineHeight:1.25,overflow:'wrap',align:'left',color:color('#182331'),...other};
}
const title=text('main','{titleText}',pos('fill','auto',0,4),16);
const number=text('label','Chapter {chapterNumber}',pos(pt(105)),10);
const secondary=(name,after='main')=>text(name,'{attr.'+name+'}',pos('fill','auto',0,3,'#'+after,'below'),10);
const background=(height,options={})=>({kind:'box',id:'wash',style:{backgroundColor:color('#fff4e0')},placement:pos('fill',height),...options});
const rule={kind:'rule',id:'rule',direction:'horizontal',placement:pos(pt(56),undefined,0,2,'#label','below'),
  color:color('#854916'),thickness:pt(1)};
const stack=[background('fill'),number,rule,{...title,placement:pos('fill','auto',0,4,'#rule','below')},secondary('lead')];
const ordinary='The harbour changed every winter. Notes on the tide and the ships filled the margins of the chart.';
const lead='The survey began in May, along the eastern coast.';
const summary='Notes from the lighthouse';
const edition='In the first edition, several islands had no names. ';
const guide='The northern passage';

export function* designs(sample,group="design"){
  function make(key,elements,options={}){
    const {span='column',level=1,named=false,double=false,minimum,attributes=true,
      before='',after=ordinary,heading=guide,enabled=true,change='title',forced=false,overrides={}}=options;
    const advancedDesign={enabled,slot:{elements},...(minimum!==undefined?{minHeight:pt(minimum)}:{})};
    const settings={span,advancedDesign,breakBefore:{enabled:forced,parity:'any'},...overrides};
    const config={
      ...options.config,locale:'en',page:{dpi:72,width:pt(options.pageWidth??400),height:pt(500),
        margins:{top:pt(20),bottom:pt(20),left:pt(20),right:pt(20)}},
      bodyText:{fontFamily:'Open Sans',fontSize:pt(10),lineHeight:pt(12),textAlign:'left',
        firstLineIndent:pt(0),hyphenation:{enabled:false},...options.body},
      layout:options.layout??{layoutType:double?'double':'single'},
      headings:{fontFamily:'Open Sans',balancing:{enabled:options.balance??false},
        levels:[{level,...(named?{}:settings)}]},
      ...(named?{headingStyles:[{id:'survey',name:'Survey',...settings}]}:{})
    };
    const attrs=['#coast',...(options.fields??[]),...(named?['style="survey"']:[]),
      ...(attributes?['lead="'+lead+'"','summary="'+summary+'"']:[])].join(' ');
    const markdown=[before,'#'.repeat(level)+' '+heading+' {'+attrs+'}',after].filter(Boolean).join('\n\n');
    const at=markdown.indexOf(options.value??(change==='lead'?lead:change==='summary'?summary:change==='body'?ordinary:heading));
    const resources=options.resources??(elements.some(e=>e.kind==='image')?[{id:'coast',kind:'bitmap',typeId:'figure',
      createdAt:0,updatedAt:0,altText:'A rocky coast',bitmap:{fileId:'coast.png',format:'png',width:90,height:30}}]:[]);
    return sample({key:(group==='design'?'slot':group)+'/'+key,markdown,resources,config},at,change==='title'?'Maritime charts and soundings along ':edition);
  }
  if(group==='breaks'){
    // Projection of consecutive manual breaks at either side of a
    // wrap and next to marks. Both spellings occur in author input.
    for(const span of ['page','column'])for(const count of [2,3]){
      for(const gap of ['','  ']){
        const sep=Array(count).fill('\\\\').join(gap);
        const options={span,named:true,double:true,overrides:{numbered:false}};
        const tag=span+'/'+count+'/'+(gap?'spaces':'tight')+'/';
        const label=text('title','{titleText}',pos('fill'),12,{inlineMarks:true});
        for(const [name,heading]of [
          ['short','A'+sep+'B'],['nonbmp','Argo'+sep+'🌊boat'],
          ['before','*Sea*'+sep+'of August'],['after','Log of'+sep+'**June**'],
          ['tail','An atlas of the eastern reaches of the river'+sep+'Delta'],
          ['middle','Autumn rain'+sep+'and the chart of the hidden harbour'],
          ['double','A'+sep+'pair of'+sep+'stars'],
          ['mixed','Over the sea \\\\ A'+sep+'day at the harbour'],
          ['end','Follow the course north'+sep+'by east.'],
          ['control','Follow the course north \\\\ by east.']
        ])yield make(tag+name,[label],{...options,heading});
      }
    }
    return;
  }
  if(group==='short'){
    for(const columns of [1,2,3,4,5])for(const keep of [true,false]){
      const tag=columns+'/'+(keep?'kept':'free')+'/';
      const repeated=ordinary+' '+ordinary;
      for(const [name,minimum,snapToGrid,after] of [
        ['full',0,true,ordinary],['one',444,true,ordinary],['two',432,true,ordinary],
        ['three',420,true,ordinary],['long',432,true,repeated],['late',447,false,repeated],
        ['foot',458,false,ordinary],['exact',460,true,ordinary],['past',500,true,ordinary],
        ['manual',444,true,':::pagebreak\n\n'+ordinary]
      ]){
        const body={avoidWidows:keep,avoidOrphans:keep,widowMinLines:2,orphanMinLines:2};
        const layout=columns>2?{layoutType:'multiple',columnCount:columns}:
          {layoutType:columns===1?'single':'double'};
        yield make(tag+name,[title],{span:'page',after,minimum,layout,body,
          pageWidth:40+columns*180,overrides:{marginBottom:pt(0),snapToGrid}});
      }
    }
    return;
  }
  if(group==='middle'){
    // A heading that can start a second band, plus controls that
    // require a new sheet. Include a second and a third occurrence.
    for(const columns of [1,2,3,4])for(const named of [false,true]){
      const layout=columns===1?{layoutType:'single'}:columns===2?{layoutType:'double'}:{layoutType:'multiple',columnCount:columns};
      const columnsKey=columns+'/'+(named?'style':'level')+'/';
      const first='# At sea {#first'+(named?' style="survey"':'')+'}';
      const last='# In port {#last'+(named?' style="survey"':'')+'}';
      const prose=n=>Array(n).fill(ordinary).join('\n\n');
      for(const [name,before,after,overrides,minimum,enabled] of [
        ['page',prose(2),ordinary,{spanBreak:true}],
        ['one','Wind.',ordinary],
        ['line',ordinary,ordinary],
        ['level',prose(columns),ordinary],
        ['uneven',prose(columns+1),ordinary],
        ['open',first+'\n\n'+prose(columns),ordinary],
        ['three',first+'\n\n'+prose(columns),ordinary+'\n\n'+last+'\n\n'+ordinary],
        ['default',prose(columns),ordinary,{},undefined,false],
        ['unsnapped',prose(columns),ordinary,{snapToGrid:false},65],
        ['shallow',prose(columns),ordinary,{},405],
        ['tall',prose(columns),ordinary,{},440],
        ['forced',prose(2)+'\n\n:::pagebreak',ordinary],
        ['grid',ordinary,prose(4),{marginBottom:pt(15)},65],
        ['free',ordinary,prose(4),{marginBottom:pt(15),snapToGrid:false},65],
        ['closing',prose(3),''],
        ['adjacent',first,ordinary],
        ['edge',prose(columns),ordinary,{},460-36*columns-60],
        ['beyond',prose(columns),ordinary,{},460-36*columns-59],
        ['spread',prose(13),ordinary],
        ['spread-free',prose(13),prose(8),{snapToGrid:false,marginBottom:pt(15)},65],
        ['balanced-even',prose(columns*2),ordinary],
        ['balanced-odd',prose(columns*2+1),ordinary],
        ['balanced-open',first+'\n\n'+prose(columns*3),ordinary],
        ['balanced-uneven',prose(13),prose(5)]
      ]){
        yield make(columnsKey+name,[title],{span:'page',named,layout,minimum,enabled,balance:name.startsWith('balanced-'),
          pageWidth:40+columns*180,before,after,
          overrides:{spanBreak:false,marginBottom:pt(0),snapToGrid:true,...overrides}});
      }
    }
    return;
  }
  if(group==='runs'||group==='panels'){
    // Keep literal line lengths stable when an edit grows the first
    // heading. Three different limits may then control a single cut.
    const line='A short line';
    const rows=n=>Array(n).fill(line).join('\\\n');
    for(const columns of [1,2,3])for(const balance of [false,true]){
      const layout=columns===1?{layoutType:'single'}:columns===2?{layoutType:'double'}:{layoutType:'multiple',columnCount:columns};
      for(const mid of [false,true]){
        const before=mid?Array(2*columns).fill(rows(3)).join('\n\n'):'';
        const tag=[columns,balance?'balanced':'open',mid?'mid':'top'].join('/')+'/';
        const common={span:'page',balance,before,layout,pageWidth:40+columns*180,
          overrides:{spanBreak:false,marginBottom:pt(0),snapToGrid:true}};
        if(group==='runs'){
          for(const minimum of [82,173,244,292])for(const n of [2,4])for(const mixed of [false,true]){
            const heads=Array.from({length:n},(_,i)=>
              (mixed&&i%2?'### ':'## ')+(i%2?'East':'The ship sailed early on Tuesday'));
            const after=[...heads,rows(3)].join('\n\n');
            yield make(tag+[minimum,n,mixed?'mixed':'same'].join('/'),[title],{...common,minimum,after});
          }
        }else{
          for(const minimum of [144,244])for(const child of [1,2])for(const kind of ['regular','short','long','repeat']){
            const pieces=kind==='short'?[2,3,2,3,2]:kind==='long'?[33]:[3,6,5];
            const style={id:'board',keepTogether:false,splitMinLines:2,
              ...(kind==='repeat'?{repeatTitle:true,continuedSuffix:'again'}:{})};
            const after=':::callout{type="board" title="Sailings"}\n'+pieces.map(rows).join('\n\n')+'\n:::';
            yield make(tag+[minimum,child,kind].join('/'),[title],{...common,minimum,after,
              layout:{...layout,boxChildSplitMinLines:child},config:{calloutStyles:[style]}});
          }
        }
      }
    }
    return;
  }
  if(group==='keepers'){
    // Keep a following heading, explicit gap or inset with an opener
    // near the foot. The active sheet and the previous cut can differ.
    const picture=position=>({id:'lamp',typeId:'figure',kind:'bitmap',caption:'Lamp.',
      createdAt:0,updatedAt:0,altText:'Brass lantern',
      bitmap:{fileId:'lamp.png',format:'png',width:200,height:240},
      placement:{position,span:'column',columns:2}});
    const callout=':::callout{type="board" title="Sailings"}\n'+
      Array.from({length:6},(_,i)=>'**Group '+i+'**\\\nMondays at ten').join('\n\n')+'\n:::';
    for(const columns of [1,2,3])for(const balance of [false,true]){
      const layout=columns===1?{layoutType:'single'}:columns===2?{layoutType:'double'}:{layoutType:'multiple',columnCount:columns};
      const tag=columns+'/'+(balance?'balanced':'open')+'/';
      const sub='## The ship sailed early on Tuesday';
      const before=Array(columns*2).fill(ordinary).join('\n\n');
      const remaining=460-36*(balance?2:columns*2)-36;
      const lines=n=>Array(n).fill(sub).join('\n\n')+'\n\n'+ordinary;
      for(const depth of [60,108,204]){
        for(const [name,after] of [
          ['body',ordinary],['one','## Port\n\n'+ordinary],['long',lines(1)],
          ['run',lines(3)],['space',':::space{lines=5}\n\n'+ordinary],
          ['whole',callout],['split',callout]
        ]){
          const config=after===callout?{calloutStyles:[{id:'board',keepTogether:name==='whole'}]}:{};
          yield make(tag+depth+'/'+name,[title],{span:'page',config,layout,balance,before,after,minimum:remaining-depth,
            pageWidth:40+columns*180,overrides:{spanBreak:false,marginBottom:pt(0),snapToGrid:true}});
        }
      }
      for(const position of ['top','bottom','inline']){
        const late=before+'\n\n::resource{id="lamp"}';
        yield make(tag+'figure/'+position,[title],{span:'page',layout,balance,before:late,after:ordinary,
          resources:[picture(position)],pageWidth:40+columns*180,
          overrides:{spanBreak:false,marginBottom:pt(0),snapToGrid:true}});
      }
    }
    return;
  }
  if(group==='titles'){
    for(const span of ['page','column']){
      const base={span,double:span==='page',named:true};
      const makeTitle=(name,heading,inlineMarks=false,other={})=>{
        const element=text('main','{titleText}',pos(pt(153)),14,{inlineMarks,...other});
        return make(span+'/'+name,[element,secondary('summary')],{...base,heading});
      };
      for(const [name,heading]of [
        ['space','Say it \\\\ out \\\\ loud.'],['tight','Three\\\\Astrolabes'],
        ['adjacent','Four\\\\\\\\seas'],['empty','\\\\The sea\\\\'],['escape','Coast\\* \\(May\\)'],
        ['italic','The *northern* passage'],['bold','Early **modern** charts'],
        ['pair','A *cold* \\\\ **morning**'],['astral','Atlas 🌊 of Ports']
      ]){
        yield makeTitle(name,heading);
        yield makeTitle(name+'/rich',heading,true);
      }
      for(const [name,lines]of [
        ['breaks','One\\nTwo\\nThree'],['pair','One\\\\Two\\\\Three'],
        ['marks','The *coast* of **May**.'],['multiline','A *star*\\nThe **night**'],
        ['nonlatin','Café 🌊 atlas'],['indent','  Some   wide   spaces.  ']
      ])for(const inlineMarks of [false,true]){
        const content=text('caption','{attr.lines}',pos(pt(132)),14,{inlineMarks});
        yield make(span+'/attr/'+name+(inlineMarks?'/rich':''),
          [content,{...title,placement:pos('fill','auto',0,3,'#caption','below')}],
          {...base,attributes:false,fields:['lines="'+lines+'"'],change:'lines',value:lines});
      }
      for(const overflow of ['clip','ellipsis','ellipsis-start','ellipsis-middle','wrap']){
        const h='Into the *open* sea';
        yield makeTitle('overflow/'+overflow,h,false,{overflow,align:'right'});
        yield makeTitle('overflow/'+overflow+'/rich',h,true,{overflow,align:'center'});
      }
      for(const [name,heading]of [['kana','うみのいきもの'],['mix','東京 \\\\ 港と波']]){
        for(const letterSpacing of [0,1.25])
          yield makeTitle(name+'/'+letterSpacing,heading,false,{fontFamily:'Noto Serif JP',
            letterSpacing:pt(letterSpacing),align:'center'});
      }
    }
    return;
  }
  if(group==='labels'){
    for(const align of ['left','center','right'])for(const width of ['auto','fill']){
      const tag=align+'/'+width+'/';
      const box={backgroundColor:color('#fff4e0'),borderRadius:pt(2),
        padding:{top:pt(2),right:pt(7),bottom:pt(5),left:pt(4)}};
      for(const [name,letterSpacing]of [['normal',0],['open',1.25],['tight',-.375]]){
        const label=text('label','{titleText}',pos(width,'auto'),14,{letterSpacing:pt(letterSpacing),align});
        yield make(tag+name,[label]);
        yield make(tag+name+'/pad',[{...label,box}],{span:'page',double:true});
      }
      yield make(tag+'middle',[text('stamp','{attr.lead}',pos(width,pt(55)),11,{verticalAlign:'middle',align,box})]);
      yield make(tag+'bottom',[text('stamp','{attr.lead}',pos(width,pt(55)),11,{verticalAlign:'bottom',align,box})]);
    }
    const nums='N={number}|D={numberDecimal}|R={numberRoman}|r={numberRomanLower}|A={numberAlpha}|a={numberAlphaLower}|C={chapterNumber}';
    for(const span of ['page','column']){
      const count=text('label',nums,pos(),10);
      yield make(span+'/roman',[count],{span,overrides:{numberingTemplate:'{1:I}'},
        after:ordinary+'\n\n# Second\n\n'+ordinary+'\n\n# Third\n\n'+ordinary});
      yield make(span+'/roman-low',[count],{span,level:2,before:'# Coast',after:ordinary+'\n\n## Next\n\n'+ordinary});
      yield make(span+'/none',[count],{span,named:true,overrides:{numbered:false}});
      for(const [place,edge]of [['below','below'],['above','above'],['beside','after']]){
        for(const at of ['start','center','end']){
          const main=text('main','{titleText}',pos(pt(153),pt(38),20,20));
          const placement=pos(pt(32),pt(2),0,0,'#main',edge);
          placement.anchor.at=at;
          yield make(span+'/'+place+'/'+at,[main,{...rule,placement}],{span});
        }
      }
      for(const field of ['title','subtitle','author','publishDate']){
        const before='---\ntitle: "Atlas at sea"\nsubtitle: "The long way home"\nauthor: "Ana Perez"\npublishDate: "2026-03-04"\n---';
        yield make(span+'/meta/'+field,[text('value','{'+field+'}',pos(),11)],{span,before});
      }
      yield make(span+'/edition',[text('value','{var.edition}',pos(),11,{textTransform:'uppercase'})],{span,
        config:{conditions:{axes:{audience:{values:['student','teacher']}},variants:{proof:{audience:'teacher'}},active:'proof'},
          variables:{edition:{$by:'audience',teacher:'Teacher book',student:'Student book'}}}});
    }
    return;
  }
  if(group==='limits'){
    for(const span of ['page','column'])for(const double of [false,true]){
      const tag=span+(double?'/two/':'/one/');
      const foot={...title,placement:pos('fill','auto',0,-2,'container','bottom-left')};
      for(const [name,minimum]of [['clear',420],['snap',459],['flush',460],['tall',550]]){
        yield make(tag+name,[background('fill'),foot],{
          span,double,minimum,overrides:{marginBottom:pt(15),snapToGrid:true}});
      }
      yield make(tag+'overhang',[background(pt(523)),foot],{span,double,named:true});
      yield make(tag+'decoration',[{...background(pt(523)),reserve:false},title],{span,double});
      yield make(tag+'unsnapped',[foot],{span,double,minimum:458,
        overrides:{snapToGrid:false,marginBottom:pt(15)}});
      yield make(tag+'low',[{...title,placement:pos('fill','auto',0,477)}],{span,double,minimum:40});
    }
    return;
  }
  for(const span of ['page','column'])for(const named of [false,true]){
    const tag=span+'/'+(named?'style':'level');
    yield make(tag+'/auto',[title],{span,named});
    yield make(tag+'/min',[title],{span,named,minimum:84,double:true});
    yield make(tag+'/stack',stack,{span,named,double:true,change:'lead'});
    yield make(tag+'/missing',stack,{span,named,attributes:false});
    yield make(tag+'/break',stack,{span,named,forced:true,before:ordinary,change:'body'});
  }
  yield make('decoration',[background(pt(190),{reserve:false}),title]);
  yield make('summary',[title,secondary('lead'),secondary('summary','lead')],{change:'summary',level:2,named:true});
  yield make('number',[number,rule,{...title,placement:pos('auto','auto',3,5,'#rule','below')}],{span:'page'});
  yield make('bottom',[{...title,placement:pos('fill','auto',0,-3,'container','bottom-left')}],{minimum:12});
  yield make('fitted',[{...title,overflow:'ellipsis-end',placement:pos(pt(96),'auto')}],{span:'page'});
  yield make('mark',[title],{level:2,heading:'On the **open sea** and the coast'});
  yield make('middle',[title],{before:ordinary,double:true,level:2});
  yield make('repeat',[title],{level:2,named:true,after:ordinary+'\n\n## Further south {style="survey"}\n\n'+ordinary});
  yield make('disabled',[title],{enabled:false});
  yield make('empty',[],{minimum:60});
  yield make('default',[],{enabled:false,span:'page'});
  const art={kind:'image',id:'map',resourceId:'coast',placement:pos(pt(46),pt(25),0,1,'container','top-right')};
  yield make('picture',[art,title]);
  yield make('intrinsic',[{...art,placement:pos(pt(82))},secondary('lead','map')],{span:'page'});
  yield make('cover',[{...art,fit:'cover',focus:{x:.7,y:.5},decorative:true},title],{minimum:44});
  yield make('link',[{...title,link:'https://example.org/atlas'}],{level:2});
  yield make('page-box',[{...background(pt(62)),placement:pos('fill',pt(62),0,0,'page')},title],{span:'page'});
  yield make('forward',[{...background({to:'#lead',edge:'bottom'}),placement:pos('fill',{to:'#lead',edge:'bottom'})},title,secondary('lead')],{named:true});
  yield make('align',[{...title,align:'center',verticalAlign:'middle',placement:pos(pt(230),pt(72),0,0,'container','top-center')}]);
  yield make('zero',[background(pt(0)),{...title,reserve:false}],{minimum:0});
  yield make('parity',[{...number,parity:'even'},title],{span:'page',double:true,forced:true,before:ordinary});
  yield make('moving',[{...title,placement:pos('fill','auto',0,-2,'container','bottom-left')}],{span:'page',minimum:72,heading:'On the old map'});
  yield make('following',[title],{span:'page',double:true,level:2,before:ordinary,after:ordinary+'\n\n'+ordinary,change:'body'});
}
