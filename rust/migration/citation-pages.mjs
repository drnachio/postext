// Print fixtures. Keep these separate from the CSL processor comparison.
const bib = [
  ':::references{format=bibtex}',
  '@book{a, author={Cole, Les}, title={A useful book}, year=2020, publisher={Example Press}}',
  '@book{b, author={García, Ana and Tan, Wei}, title={The second book}, year=2019, publisher={Publishing House}}',
  '@article{c, author={Brown, Susan}, title={Punctuation in type}, year=2017, journal={Typography}, volume=3, pages={1-17}, doi={10.1111/type.17}}',
  '@book{d, author={Young, Lee}, title={Uncited book}, year=2014, publisher={House}}',
  ':::'
].join('\n');
const text='In this text [@a] and [@b, p. 23] we see *something* about @c.\n\nAnother note [see @a; @b; @c].';
const docs=[];
function add(name,s,opts={},other={}){
  const cfg={layout:{layoutType:'single'}, bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false}},
    citations:opts,...other};
  docs.push([name,s+'\n\n'+bib+'\n',cfg]);
}
add('auto',text);
add('placed',text+'\n\n:::bibliography{title="Further reading"}\n:::\n\nAfter the list.');
add('suppress',text,{bibliography:{auto:false}});
add('nocite',"---\nnocite: '@*'\n---\n\nThis edition lists every book.",{bibliography:{includeUncited:true}});
add('unresolved','These [@none] and those [@b; @unknown] or @none.');
add('accent','As **[@a]** and *[@b]*, or @b [pp. 11-13].',{style:'chicago-author-date'},{locale:'es'});
add('split','From [@a].\n\n:::bibliography{scope=new}\n:::\n\nLater [@b; @a].\n\n:::bibliography{scope=new}\n:::',{style:'ieee'});
const chapters='# First\n\nCheck [@c; @a].\n\n# Second\n\nAgain [@a; @b].';
add('sections',chapters,{style:'ieee',numbering:'chapter',bibliography:{scope:'chapter'}});
add('byChapter',chapters,{style:'chicago-author-date',bibliography:{scope:'chapter'}});
add('authored','Here [^n] then [@a].\n\n[^n]: Read [@c, p. 8].',{style:'ieee'});
add('notes','Observe [@a, p. 5] and [@a, p. 17] and @b.\n\nAgain [@a].',{style:'chicago-notes-bibliography'});
add('nested','Observe [^n] and [@a].\n\n[^n]: Read [@b].',{style:'chicago-notes-bibliography'});
for(const marker of ['style','superscript','parentheses','brackets','corner']){
  add('number-'+marker,text,{style:'ieee',marker});
}
add('right',text,{style:'ieee',bibliography:{labelAlign:'right',doi:'text'}});
add('compact',text,{bibliography:{doi:'hide',title:'',fontSize:{value:9,unit:'pt'},entrySpacing:{value:0,unit:'em'}}});
add('columns',Array(9).fill(text).join('\n\n'),{style:'nature'},{layout:{layoutType:'double'}});
export const cases=docs;
