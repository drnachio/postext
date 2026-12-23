// A scoped column group is a physical layout object. Its warning
// points at the opening fence. The frame covers the complete passage.
import {strict as assert} from 'node:assert';
const pt=value=>({value,unit:'pt'});
const config={locale:'en',
  page:{dpi:72,width:pt(240),height:pt(300),margins:{top:pt(20),bottom:pt(20),left:pt(20),right:pt(20)}},
  header:{elements:[]},footer:{elements:[]},
  bodyText:{fontFamily:'EB Garamond',fontSize:pt(10),lineHeight:pt(13),textAlign:'left',
    firstLineIndent:pt(0),hyphenation:{enabled:false},paragraphSpacing:false},
  layout:{layoutType:'single',gutterWidth:pt(12),columnRule:{lineWidth:pt(1),color:{hex:'#ff0000',model:'hex'}}},
};
const attrs='count=6 flow=zigzag', change='count=2 flow=snake';
const markdown='Marée.\n\n:::columns{'+attrs+' rule}\nA.\n\nB.\n\nC.\n\nD.\n\nE.\n\nF.\n:::\n\nAfter.';
const start=markdown.indexOf(attrs);
const address={op:'fragment',page:0,fragment:1};
const anchor={chapter:0,utf16:markdown.indexOf('A.')};
const focus={chapter:0,utf16:markdown.indexOf('F.')+2};
const query={op:'columnNotices'};

export function columnCases(cases,data,font,title){
  data.columnSource=markdown;
  data.columnChange=change;
  cases.columns=[font,title,[{op:'open',config},'columnSource'],[{op:'compose'}],
    [address],[{op:'fragment',page:0,fragment:2,glyphs:true}],[{op:'caret',...anchor}],
    [query],[{op:'contentNotices'}],[{op:'capabilities'}],
    [{op:'select',selections:[{anchor,focus}]}],[{op:'page',page:0}],
    [{op:'edit',chapter:0,unit:'utf16',revision:0,start,end:start+attrs.length},'columnChange'],
    [address],[query],[{...query,revision:1}],[{...address,revision:1}]];
  return ({columns:r})=>{
    const f=r[4], g=f.callout.groups[0], next=r[13].callout.groups[0];
    assert.equal(r[3].pages,1);
    assert.deepEqual(f.block,[0,1]);
    assert.deepEqual(g.block,f.block);
    assert.deepEqual(g.source,f.source);
    assert.equal(g.source.start.utf16,markdown.indexOf(':::'));
    assert.equal(g.source.end.utf16,markdown.lastIndexOf(':::')+3);
    assert.equal(g.source.start.utf8,g.source.start.utf16+1);
    assert.equal(g.narrow,true);
    assert.equal(g.continued,false);
    assert.equal(g.parallel,false);
    assert.deepEqual(f.callout.children,[2,8]);
    assert.equal(g.columns.length,6);
    assert.equal(g.rules.length,5);
    for(const [i,c] of g.columns.entries()){
      assert.deepEqual(c.children,[i+2,i+3]);
      assert.deepEqual(c.bounds,[20+35.5*i,33,22.5,13]);
      assert.equal(r[11].fragments[c.children[0]].parent,1);
    }
    assert.equal(r[5].lines[0].text,'A.');
    assert(r[6]!==null && r[10].length>0);
    const [unknown,narrow]=r[7];
    assert.equal(r[7].length,2);
    assert.equal(unknown.kind,'columnsFlowUnknown');
    assert.equal(unknown.value,'zigzag');
    assert.equal(narrow.kind,'columnsTooNarrow');
    assert.equal(narrow.widthPx,22.5);
    assert.equal(narrow.columns,6);
    assert.equal(narrow.page,0);
    assert.deepEqual(unknown.source,narrow.source);
    assert.equal(narrow.source.end.utf16,markdown.indexOf('}')+1);
    assert.deepEqual(r[8],[]);
    assert.equal(r[9].columnGroups,true);
    assert.equal(next.narrow,false);
    assert.equal(next.columns.length,2);
    assert.equal(next.rules.length,1);
    assert.deepEqual(next.columns.map(c=>c.children),[[2,5],[5,8]]);
    assert.deepEqual(r[14],[]);
    assert.equal(r[12].revision,1);
    assert.deepEqual(r[15],r[14]);
    assert.deepEqual(r[16],r[13]);
  };
}
