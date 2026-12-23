// Compare the font of every non-space scalar using the original display
// placement and the selected face of the native shaped run.
import assert from 'node:assert/strict';
import {load} from './faces.mjs';
import {callouts as tabs} from './callout-pages.mjs';
import {placed as blocks} from './statement-pages.mjs';
const {placeBodyLine}=await load('paint/displayList/lines');
const color=hex=>({hex,model:'hex'});

export function* callouts(sample){
  const base=[...tabs(sample)].at(-1);
  assert.equal(base.key,'tabs/run-in');
  const words='A *coast at sea* **Bold** ***Both***.';
  const inside=(text,attrs='')=>':::callout{type="card"'+attrs+'}\n'+text+'\n:::';
  function make(name,markdown,settings={}){
    const config=structuredClone(base.config);
    const card=config.calloutStyles[0];
    const {emphasis='italic',italic=false,locale='en',family='Open Sans'}=settings;
    config.locale=locale;
    const body=config.bodyText;
    Object.assign(body,{fontFamily:family,emphasis,blockquote:{italic},
      boldColor:color('#133659'),italicColor:color('#247435')});
    card.body={italic};
    if(!settings.run)delete card.numbering;
    else Object.assign(card.numbering,settings.numbering??{});
    if(settings.width)config.page.width.value=settings.width;
    if(settings.weight)body.fontWeight=settings.weight;
    const at=markdown.indexOf(settings.edit??'coast');
    assert(at>=0,name);
    return {...sample({key:'emphasis/'+name,config,markdown,resources:[]},at,settings.insert??'new '),
      inspectEmphasis:true};
  }
  for(const [code,family] of [['sans','Open Sans'],['serif','EB Garamond']]){
    for(const emphasis of ['italic','bold','color','overline']){
      const opts={family,emphasis};
      for(const [key,text,italic] of [
        ['prose',words,false],['list','- '+words,false],['quote','> '+words,true],
        ['roman',inside(words),false],['slanted',inside(words),true],
      ])yield make([code,emphasis,key].join('-'),text,{...opts,italic});
    }
  }
  for(const italic of [true,false]){
    for(const [kind,text] of [['list','- '+words],['prose',words],['quote','> '+words]]){
      for(const numbered of [false,true]){
        const settings={run:true,italic,numbering:{italic:numbered}};
        yield make('run-'+kind+'-'+italic+'-'+numbered,inside(text,' title="Route"'),settings);
      }
    }
  }
  yield make('upright-quote','> '+words);
  yield make('wrap',inside(words+' *Still here.*'),{italic:true,width:142});
  yield make('wrap-rule',inside(words+' *Still here.*'),{italic:true,width:142,emphasis:'overline'});
  yield make('link',inside('Follow [the *coast*](https://example.com) here.'),{italic:true});
  yield make('semi',inside(words),{italic:true,weight:600});
  yield make('auto',inside(words),{italic:true,emphasis:'auto'});
  for(const family of ['Noto Naskh Arabic','Noto Kufi Arabic']){
    for(const emphasis of ['auto','bold','color','overline']){
      yield make((family.includes('Kufi')?'kufi':'naskh')+'-'+emphasis,
        'أول *نجم البحر* ثم **قمر**.',{family,locale:'ar',emphasis,edit:'نجم',insert:'نور '});
    }
  }
}

function inspect(line,block){
  const placed=placeBodyLine(line,block,false,undefined);
  const runs=placed.line.runs.slice().sort((a,b)=>a.textStart-b.textStart);
  const faces=[];
  for(const run of runs){
    const match=/^(italic )?(\d+) ([\d.]+)px (.+)$/.exec(run.fontString);
    assert(match,run.fontString);
    for(const c of run.text)if(!/\s/u.test(c))
      faces.push([c,match[4],Number(match[2]),!!match[1],Number(match[3]),run.color.toLowerCase()]);
  }
  const rules=(line.marks??[]).filter(m=>m.kind==='line'&&block.emphasis==='overline')
    .map(m=>[m.x,m.y,m.length,m.thickness,(m.color??block.color).toLowerCase()]);
  return {faces,rules};
}

export function placed(doc){
  const view=blocks(doc);
  const lines=[];
  for(const p of doc.pages)for(const col of p.columns)for(const b of col.blocks){
    if(!['paragraph','listItem','blockquote','heading'].includes(b.type))continue;
    for(const l of b.lines)lines.push(inspect(l,b));
  }
  assert.equal(lines.length,view.rows.reduce((n,r)=>n+r.lines.length,0));
  return {...view,lines};
}
