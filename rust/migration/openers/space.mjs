// Real body columns with a visible probe on both sides of explicit space.
// The two versions differ by one source insertion before the final row.
const pt=value=>({value,unit:'pt'});
const gap=n=>n===null?':::space':':::space{lines="'+n+'"}';
const a='Arrival.',b='Departure.';
const join=(...lines)=>lines.join('\n\n');

export function* spaces(sample, invalid=false){
  const cases=[
    ['none',join(a,b)],
    ['start',join(gap(3),b)],
    ['tail',join(b,gap(2))],
    ['double',join(a,gap(1),gap(2),b)],
    ['page',join(a,':::pagebreak',gap(3),b)],
    ['column',join(a,':::columnbreak',gap(2),b)],
    ['new-page',join(a,gap(4),':::pagebreak',b)],
    ['new-column',join(a,gap(4),':::columnbreak',b)],
    ['partial',join(a,gap(10),b)],
    ['exact',join(a,gap(11),b)],
    ['excess',join(a,gap(13),b)],
    ['sum',join(a,gap(7),gap(6),b)],
    ['number',join(a,gap(3),':::numbering{startAt=6}',gap(1),b)],
    ['title',join(a,'## Port',gap(2),b)],
    ['keep',join(a,'## Port',gap(4),gap(3),b)],
    ['inset',join(a,gap(2),':::callout{title="Ships"}\n'+b+'\n:::')],
    ['within',join(':::callout{title="Ships"}\n'+a,gap(2),b+'\n:::')],
    ['margins',join(a,gap(2),b)],
    ...[null,'','0','-2','0.5','2.25','20','21','100','٣','४','７','2e0','oops'].map((value,i)=>[
      'input-'+i,join(a,gap(value),b)
    ])
  ];
  for(const mode of ['single','double','vertical','free']){
    const vertical=mode==='vertical',double=mode==='double';
    const layout={layoutType:double?'double':'single',writingMode:vertical?'vertical-rl':'horizontal-tb'};
    for(const [name,markdown]of cases){
      const config={locale:'en',page:{dpi:72,width:pt(vertical?184:double?420:240),height:pt(vertical?240:184),
        margins:{top:pt(20),bottom:pt(20),left:pt(20),right:pt(20)}},
        layout,headings:{fontFamily:'Open Sans',balancing:{enabled:false}},
        bodyText:{fontFamily:'Open Sans',fontSize:pt(10),lineHeight:pt(12),textAlign:'left',
          firstLineIndent:pt(0),hyphenation:{enabled:false},
          // Preserve the draft inputs separately for a validation regression.
          [invalid?'snapToGrid':'snapTopToGrid']:mode!=='free',
          ...(name==='margins'?(invalid?{marginTop:pt(6),marginBottom:pt(8)}:{paragraphSpacing:pt(8)}):{})}};
      const at=markdown.indexOf(b);
      yield sample({key:'space/'+mode+'/'+name,config,resources:[],markdown},at,'Late ');
    }
  }
}

// Column and inset leading differ on purpose. The final row after
// the box also observes any space left at the foot of the frame.
export function* inside(sample){
  const cases=[
    ['plain',join(a,b)],
    ['start',join(gap(2),a,b)],
    ['tail',join(a,b,gap(2))],
    ['between',join(a,gap(2),b)],
    ['fraction',join(a,gap('١.٥'),b)],
    ['twice',join(a,gap(2),gap('۰.۵'),b)],
    ['answer',gap(3)],
    ['continuation',join(Array(9).fill('North.').join('\\\n'),gap(1),a,b)]
  ];
  for(const columns of [1,2])for(const title of ['', 'Ships'])for(const leading of [12,16,19]){
    for(const spacing of [0,5]){
      for(const [name,children]of cases){
        const note=':::callout{type="board" title="'+title+'"}\n'+children+'\n:::';
        const markdown=join('Harbour.',note,'Tide.');
        const key=['inside',columns,title?'title':'bare',leading,spacing,name].join('/');
        const config={locale:'en',page:{dpi:72,width:pt(columns===2?440:240),height:pt(244),
          margins:{top:pt(20),bottom:pt(20),left:pt(20),right:pt(20)}},
          layout:{layoutType:columns===2?'double':'single'},
          headings:{fontFamily:'Open Sans',balancing:{enabled:false}},
          bodyText:{fontFamily:'Open Sans',fontSize:pt(10),lineHeight:pt(12),textAlign:'left',
            firstLineIndent:pt(0),hyphenation:{enabled:false}},
          calloutStyles:[{id:'board',title:'',keepTogether:false,body:{
            fontSize:pt(10),lineHeight:pt(leading),paragraphSpacing:pt(spacing)
          }}]};
        yield sample({key,markdown,resources:[],config},markdown.indexOf('Harbour.'),'Late ');
      }
    }
  }
}

// Exercise the block above and below a heading independently. The edit
// changes a word without changing the configured measures.
export function* grids(sample){
  const paths=['global','level','named'];
  for(const mode of ['single','double','vertical']){
    const double=mode==='double', vertical=mode==='vertical';
    for(const path of paths)for(const body of [false,true])for(const top of [false,true]){
      for(const foot of ['off','on','regain']){
        const rule={snapTopToGrid:top,snapToGrid:foot==='on',regainGrid:foot==='regain'};
        const base=path==='global'?rule:{snapTopToGrid:!top,snapToGrid:foot!=='on',regainGrid:foot!=='regain'};
        const global={...base,fontFamily:'Open Sans',balancing:{enabled:false}};
        const h=path==='named'?'## Port {style="harbour"}':'## Port';
        for(const [name,parts]of [
          ['plain',[a,h,b]],
          ['fraction',[a,gap('١.٢٥'),h,gap('۰.۵'),b]],
          ['keep',[a,h,gap(4),gap(3),b]],
          ['pair',[a,h,'### East',b]],
        ]){
          const markdown=join(...parts);
          const config={locale:'en',page:{dpi:72,width:pt(vertical?184:double?420:240),height:pt(vertical?240:184),
            margins:{top:pt(20),bottom:pt(20),left:pt(20),right:pt(20)}},
            layout:{layoutType:double?'double':'single',writingMode:vertical?'vertical-rl':'horizontal-tb'},
            headings:path==='level'?{...global,levels:[{level:2,...rule}]}:global,
            ...(path==='named'?{headingStyles:[{id:'harbour',name:'Harbour',...rule}]}:{}),
            bodyText:{fontFamily:'Open Sans',fontSize:pt(10),lineHeight:pt(12),textAlign:'left',
              firstLineIndent:pt(0),snapTopToGrid:body,hyphenation:{enabled:false}}};
          const key=['grids',mode,path,+body,+top,foot,name].join('/');
          yield sample({key,markdown,resources:[],config},markdown.indexOf(b),'Late ');
        }
      }
    }
  }
}
