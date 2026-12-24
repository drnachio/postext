// scores.mjs REPLAY INPUTS: draw the scores the native engine asks for, as a
// host does, and write each input with its engravings.
import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {p} from './faces.mjs';

const [,,replay,file]=process.argv;
const music=/```(abc|musicxml|mei|humdrum|score)|"kind":"score"/;
const rows=readFileSync(file,'utf8').split('\n').filter(Boolean);
await p.initMusicEngine();
const out=rows.map(line=>{
  if(!music.test(line.replaceAll('\\"','"')))return line;
  const row=JSON.parse(line);delete row.engravings;
  const ask=spawnSync(replay,['--named',process.env.POSTEXT_NAMED_FONTS,'--smoke'],
    {input:JSON.stringify({...row,scoreRequests:true})+'\n',encoding:'utf8',maxBuffer:1<<28});
  if(ask.status!==0)throw new Error(`${row.key}: ${ask.stderr.slice(-400)}`);
  const wanted=JSON.parse(ask.stdout.trim().split('\n').at(-1));
  row.engravings=wanted.control.map(r=>{
    const drawn=p.renderScore(r.source,r.format,r.width,{staffSizePx:r.staffSize,font:r.musicFont,
      textFont:r.textFont,spacing:r.spacing,barNumbers:r.barNumbers,systemSpacing:0});
    return {...r,systems:drawn.systems.map(s=>({width:s.widthPx,height:s.heightPx,svg:s.svg}))};
  });
  console.log(row.key,row.engravings.map(e=>e.systems.length).join(' '));
  return JSON.stringify(row);
});
writeFileSync(file,out.join('\n')+'\n');
