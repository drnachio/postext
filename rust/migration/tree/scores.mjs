// Draw the music each case waits for and write it into the cases, as a host
// does for the native engine. 1.x draws it while it composes.
//   document_tree CASES.jsonl WANTED.jsonl --scores
//   node scores.mjs CASES.jsonl WANTED.jsonl
import {readFileSync,writeFileSync} from 'node:fs';
process.env.POSTEXT_RECIPE_FACES='1';
const {p}=await import('../openers/faces.mjs');
await p.initMusicEngine();
const [,,file,wanted]=process.argv;
const rows=name=>readFileSync(name,'utf8').split('\n').filter(Boolean).map(line=>JSON.parse(line));
const scores=new Map(rows(wanted).map(row=>[row.key,row.scores]));
const drawn=r=>{
  const {systems,...rest}=p.renderScore(r.source,r.format,r.width,{staffSizePx:r.staffSize,font:r.musicFont,
    textFont:r.textFont,spacing:r.spacing,barNumbers:r.barNumbers,systemSpacing:0});
  return {...r,title:rest.title,composer:rest.composer,systems:systems.map(s=>({width:s.widthPx,height:s.heightPx,svg:s.svg}))};
};
writeFileSync(file,rows(file).map(row=>{
  const list=scores.get(row.key)??[];
  return JSON.stringify(list.length?{...row,engravings:list.map(drawn)}:row)+'\n';
}).join(''));
