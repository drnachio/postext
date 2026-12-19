// Inputs for callout measurement and pagination. References are projected
// by layout-host against the independently built 1.x package.
const em = value => ({value,unit:'em'});
const pt = value => ({value,unit:'pt'});
const small = {width:pt(280),height:pt(290)};
const base = {layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},bodyText:{hyphenation:{enabled:false}}};
const box = (text,attrs='') => ':::callout'+(attrs?'{'+attrs+'}':'')+'\n'+text+'\n:::';
const surround = c => 'It was\n\n'+c+'\n\nnever too late.';
const sentence = 'The water beyond the trees reflected the lantern. ';
const record=(id,markdown,settings={},config={})=>[id,markdown,
  {...base,...(Object.keys(settings).length?{calloutStyles:[{id:'note',...settings}]}:{}),...config}];
const simple=box('A remark.');
const titled=box('A remark.','title="Stop"');
const multi=box('First paragraph.\n\nSecond paragraph.','title="Things to do"');
export const cases=[
  record('bare',simple),
  record('first',titled+'\n\nMore text.'),
  record('last','Some words here.\n\n'+titled),
  record('plain',surround(simple)),
  record('title',surround(titled)),
  record('adjacent',surround(titled+'\n\n'+simple)),
  record('multi',surround(multi)),
  record('body',surround(multi),{body:{firstLineIndent:pt(0),fontSize:pt(10),lineHeight:em(1.3)}}),
  record('title-scale',surround(titled),{titleStyle:{fontSize:pt(16),lineHeight:em(1.25),gap:pt(3),indent:em(1)}}),
  record('untitled-default',surround(simple),{title:'Notice'}),
  record('custom-padding',surround(titled),{padding:{left:em(2),top:em(.3),bottom:em(1),right:em(1)}}),
  record('custom-margins',surround(titled),{marginTop:pt(4),marginBottom:pt(12)}),
  record('no-grid',surround(titled),{snapToGrid:false}),
  record('snap-top',surround(simple),{snapTopToGrid:true}),
  record('list',surround(box('- Apple\n- Pear\n- Orange','title="Menu"'))),
  record('italic',surround(box('Something **bold** and *italic*.'))),
  record('small-page',surround(box(sentence.repeat(4).trim(),'title="Book"')),{},{page:small}),
  record('big-title',surround(box('Short.', 'title="'+sentence.repeat(2).trim()+'"')),{},{page:small}),
  record('columns',surround(multi),{},{layout:{layoutType:'double'}}),
  record('page-span',surround(multi),{span:'page'},{layout:{layoutType:'double'}}),
  record('inner-columns',surround(box('First.\n\nSecond.\n\nThird.\n\nFourth.')),{columns:2}),
  record('push',surround(sentence.repeat(7).trim()+'\n\n'+titled),{},{page:small}),
  record('split',surround(box(sentence.repeat(16).trim(),'title="Book"')),{keepTogether:false,repeatTitle:true},{page:small}),
];
