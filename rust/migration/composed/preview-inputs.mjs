// The same edit is used for preview, commitment and an independent
// session opened from the changed Markdown. All ranges are exclusive.
import {jpFace,readingInputs} from './reading-inputs.mjs';

export function previewInputs(fixture,includeLiterals=false){
  const px=value=>({value,unit:'px'});
  const color=hex=>({model:'hex',hex});
  const first='EB Garamond';
  const face='Noto Serif JP';
  const sources={
    [face]:jpFace,
    [first]:'packages/postext-cli/fonts/EBGaramond-400.ttf',
    'Open Sans':'packages/postext-cli/fonts/OpenSans-400.ttf',
    'Plex Arabic':'packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf',
  };
  const rows=[];
  const book=readingInputs(fixture)[0];
  const base={
    bodyText:{fontFamily:first,fontSize:px(16),hyphenation:{enabled:false},textAlign:'left'},
    header:{elements:[]},footer:{elements:[]}
  };
  function add(key,markdown,find,text,config=base,families=[first],locale='en'){
    const start=markdown.indexOf(find);
    if(start===-1)throw Error(key);
    const end=start+find.length;
    const fonts=families.map(family=>[family,sources[family]]);
    rows.push({key,markdown,config,locale,fonts,edit:{chapter:0,start,end,text,unit:'utf16'},
      changed:markdown.slice(0,start)+text+markdown.slice(end)});
  }
  add('ordinary','Café at the port.','port','harbour');
  add('opening',':::paragraphs{style=first}\n“Été enfin. The light came through the window.\n:::\n\nPlain.',
    'É','W',{...base,paragraphStyles:[{id:'first',dropCap:{lines:2,punctuation:'hang'}}]});
  add('leader','Café :tab{at=12em leader=.} 5\n\nPlain.','5','9');
  const inline={fontSize:px(13),color:color('#15171c'),background:color('#eceae4'),
    borderColor:color('#d3d0c7'),borderWidth:px(0.5),borderRadius:px(2),paddingX:px(4),paddingY:px(2)};
  const code={...base,codeStyle:{fontFamily:'Open Sans',inline}};
  if(includeLiterals){
    add('reduced',':::paragraphs{style=note}\nLuz `Café` fin.\n:::','Café','iı PATH',
      {...code,paragraphStyles:[{id:'note',smallCaps:true}]},[first,'Open Sans']);
    add('silent','Press `echo` now.','echo','\u00ad',code,[first,'Open Sans']);
    add('mixed-cells','先生の本に`x`と私の名。','x','echo',
      {...code,bodyText:{...base.bodyText,fontFamily:face}},[face,'Open Sans'],'ja');
  }
  add('code','Write `echo Café` here, or `exit`.','Café','cacao',code,[first,'Open Sans']);
  add('code-wrap','Write `echo Café and watch all the news` here.','Café','cacao',
    {...code,page:{width:px(192),height:px(500),margins:{top:px(14),bottom:px(14),left:px(14),right:px(14)}}},
    [first,'Open Sans']);
  add('code-split','Write `echo Café and watch all the news` here.','Café','cacao',
    {...code,page:{width:px(275),height:px(700),margins:{top:px(14),bottom:px(14),left:px(14),right:px(14)}}},
    [first,'Open Sans']);
  add('chip','Total :chip[52.5]{style="field" field="row.price" format="currency"}.',
    '52.5','52.7',{...base,chipStyles:[{id:'field',minWidth:px(70)}]});
  add('rtl','اللغة العربية وكتاب','كتاب','قلم',{...base,bodyText:{...base.bodyText,
    fontFamily:'Plex Arabic'}},['Plex Arabic'],'ar');
  add('math','Set $x+1$ equal to two.','two','three');
  for(const mode of ['vertical-rl','vertical-lr']){
    const config=structuredClone(book.config);
    config.layout.writingMode=mode;
    add('cells-'+mode,'本の！？本12本','！？','？！',config,[face],'ja');
    add('ruby-'+mode,book.markdown,'せん','せ',config,[face],'ja');
  }
  return rows;
}
