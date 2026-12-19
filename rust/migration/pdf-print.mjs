// Press and screen controls separate from the archival and form sets.
// Keep the two resolved PDF options distinct from the project settings.
const pt=value=>({value,unit:'pt'});
const cutLines={enabled:true,bleed:pt(9),markOffset:pt(6),markLength:pt(12)};
const print=standard=>({print:{standard,outputProfile:'fogra39'}});
const color=colorSpace=>({colorSpace,forceColorSpace:true});
const paper={backgroundColor:{model:'hex',hex:'#f5eede'}};
const marks={page:{cutLines}};
const negative={pageNegative:true};
export const production=[
  ['',{outlines:false}],
  ['',color('grayscale')],
  ['2u ua1',color('grayscale')],
  ['',color('cmyk'),print('none')],
  ['2u ua1',color('cmyk'),print('none')],
  ['',{},print('pdfx1a')],
  ['',{},print('pdfx4')],
  ['1b',{accessible:false},print('pdfx1a')],
  ['',{},marks],
  ['2b ua1',{}, {...print('pdfx4'),...marks}],
  ['',{}, {page:{cutLines,...paper}}],
  ['',{}, {page:paper}],
  ['',{}, {},negative],
  ['2b',color('grayscale'),{},negative],
  ['1a',{}, {},negative],
  ['',{},print('pdfx1a'),negative],
  ['2u',{}, {},{outlines:false}],
  ['',{}, {page:{cutLines:{enabled:true}}}],
];
