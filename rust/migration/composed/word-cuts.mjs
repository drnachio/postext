// Compare the word-level VDT and content warnings independently of
// the measured geometry of the same words in word-joints.mjs.
import {slashes,thresholds,zones} from './word-joints.mjs';

export function collect(add,body,pt){
  const put=tag=>(key,md,opts)=>add(tag+'-'+key,md,{...opts,measure:false});
  slashes(put('ordinary'),body,false,false);
  slashes(put('dictionary'),body,true,false);
  slashes(put('ragged'),body,true,true);
  zones(put('zones'),body,pt);
  thresholds(put('thresholds'),body);
  const words={
    latin:'internationalization',capital:'CLIMATE',mark:'e\u0301lection',shy:'ap\u00adplication',
    zws:'post\u200btext',dash:'letter-press',slug:'non‑breaking',link:'[Book–Now](https://example.org/ref)',
    slash:'PDF/UA',space:'Blue\u00a0Mountain',digits:'123456789012345',price:'3,600',
    arabic:'فلسطينية',url:'https://abc.xyz/paper',
  };
  for(const [name,value] of Object.entries(words)){
    for(const mode of ['plain','styled','frame','ragged','justify']){
      const optimal=mode==='justify';
      const text=name==='link'||mode==='plain'?value:'**'+value+'**';
      const config={bodyText:{...body,...(name==='arabic'?{fontFamily:'Plex Arabic'}:{}),
        textAlign:optimal?'justify':'left',optimalLineBreaking:optimal,optimalRagged:optimal,
        hyphenation:{enabled:mode==='ragged'||optimal,ragged:true,locale:'en-us'}}};
      for(const width of [25,40,60,106]){
        const timed=mode==='styled'&&width===25&&['latin','capital','digits','arabic','slash'].includes(name);
        add(['cut',name,mode,width].join('-'),'echo '+text+' end.',{width,frame:mode==='frame',config,measure:timed});
      }
    }
  }
}

const selected=new Set(['wordDividedByCharacter','wordDividedBySyllable','unbreakableWordOverflow','numberOverflow']);

export function project(doc){
  const words=[],ranges=[],flags=[],divisions=[],overflow=[];
  for(const block of doc.blocks)for(const l of block.lines){
    const i=words.length;
    words.push([block.pageIndex,l.text]);
    ranges.push([l.sourceStart,l.sourceEnd]);
    if(l.hyphenated||l.hardHyphen)flags.push([i,!!l.hyphenated,!!l.hardHyphen]);
    if(l.wordDivided)divisions.push([i,l.wordDivided]);
    if(l.wordOverflow||l.numberOverflow)overflow.push([i,!!l.wordOverflow,!!l.numberOverflow]);
  }
  const findings=(doc.contentWarnings??[]).filter(w=>selected.has(w.kind))
    .map(w=>[w.kind,w.pageIndex,w.sourceStart,w.sourceEnd,w.text]);
  return {words,ranges,flags,divisions,overflow,findings};
}
