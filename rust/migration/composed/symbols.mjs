// Compare the font list the publication actually names with the fonts
// that happen to be registered for other styles in the same engine.
import {capture} from './spacing.mjs';
import {details,sample} from './initials.mjs';

export function cases(){
  const examples=[];
  const script=[
    ['he','he','שלום עברית. אבג.'],['pointed','he','שָׁלוֹם עִבְרִית.'],
    ['mixed','en','A catalogue of books with שלום on the cover.'],
    ['latin','en','And then there were two.'],['cyrillic','ru','Ночь. Улица. Фонарь.'],
    ['arabic','ar','باب.'],['greek','el','Αρχή και τέλος.'],
    ['digits','en','2026. A year in print.'],
  ];
  for(const [name,locale,opening] of script){
    const text=opening+' Next came spring. The garden turned green. Two birds sang in a tree and the sun came out.';
    for(const [key,settings,style,cap] of [
      ['auto',{},{}],['explicit',{symbolFont:'Open Sans'},{}],
      ['same',{symbolFont:'EB Garamond'},{}],['chosen',{},{fontFamily:'Open Sans'}],
      ['letter',{},{},{fontFamily:'Open Sans'}],
      ['leading',{symbolFont:'Open Sans'},{},{leadIn:{words:3}}],
      ['reverse',{direction:'rtl',symbolFont:'Open Sans'},{}],
    ]){
      examples.push(sample(name+'-'+key,{text,locale,settings,style,cap}));
    }
  }
  return examples;
}

export function run(p,src,assets){
  capture(p,assets,cases(),['he-auto','he-explicit','mixed-explicit'],details);
}
