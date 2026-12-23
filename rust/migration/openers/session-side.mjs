// A consumer can distinguish an available side text column from a
// reserved slot on both the original and the edited sheet.
import {strict as assert} from 'node:assert';
const pt=value=>({value,unit:'pt'});
const config={locale:'en',
  page:{dpi:72,width:pt(540),height:pt(162),margins:{top:pt(20),bottom:pt(20),left:pt(20),right:pt(20)}},
  header:{elements:[]},footer:{elements:[]},
  bodyText:{fontFamily:'EB Garamond',fontSize:pt(10),lineHeight:pt(13),textAlign:'left',
    firstLineIndent:pt(0),hyphenation:{enabled:false},paragraphSpacing:false},
  layout:{layoutType:'oneAndHalf',sideColumnRole:'floats',sideColumnSide:'left',
    sideColumnPercent:'wide',gutterWidth:pt(12)},
  headings:{balancing:{enabled:false}},
};
const markdown='Marée.\n\nCape.';
const anchor={chapter:0,utf16:0},focus={chapter:0,utf16:markdown.length};
const diagnostic={op:'diagnostic',index:0};
const issue={path:'layout.sideColumnPercent',value:'wide',used:'33'};

export function sideCases(cases,data,font,title){
  data.sideSource=markdown;
  data.sideChange='New context.\n\n';
  cases.side=[font,title,[{op:'open',config},'sideSource'],[{op:'compose'}],
    [{op:'fragment',page:0,fragment:0}],[diagnostic],[{op:'caret',...anchor}],
    [{op:'diagnostics'}],[{op:'preflight',includeContent:true}],[{op:'capabilities'}],
    [{op:'select',selections:[{anchor,focus}]}],[{op:'page',page:0}],
    [{op:'edit',chapter:0,unit:'utf16',revision:0,start:0,end:0},'sideChange'],
    [{op:'page',page:0,revision:1}],[{...diagnostic,revision:1}],[{op:'diagnostic',index:99}]];
  return ({side:r})=>{
    assert.equal(r[3].pages,1);
    assert.equal(r[4].lines[0].text,'Marée.');
    assert(r[6]!==null && r[10].length>0);
    assert.equal(r[9].sideColumns,true);
    for(const finding of [r[5],r[7][0],r[8].content[0],r[14]]){
      assert.equal(finding.code,'sideColumnPercentClamped');
      assert.deepEqual(finding.sideColumn,issue);
    }
    assert.equal(r[15],null);
    for(const [page,used] of [[r[11],26],[r[13],39]]){
      const [main,side]=page.columns;
      assert.deepEqual(main.flow,[197,20,323,122]);
      assert.equal(main.used,used);
      assert(!('reservedForFloats' in main));
      assert.deepEqual(side.flow,[20,20,165,122]);
      assert.equal(side.index,1);
      assert.equal(side.reservedForFloats,true);
      assert.equal(side.used,0);
      assert.deepEqual(side.fragments,[]);
      assert(page.fragments.every(f=>f.column===0));
    }
  };
}
