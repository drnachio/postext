// Read resolved settings through a public composition. No text is needed
// to determine the spine, regional rules or paragraph-break defaults.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';

const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({onUnmeasuredFont:()=>{}});
const emit=(id,config)=>{
  const doc=p.buildDocument({markdown:''},config);
  const c=doc.config;
  const {grid,...cjk}=c.cjk;
  const settings={binding:c.page.binding,rtl:c.direction==='rtl',
    balance:c.headings.balancing.enabled&&c.headings.balancing.trailing!==false,
    widows:c.bodyText.avoidWidows,orphans:c.bodyText.avoidOrphans,cjk};
  assert.equal(doc.binding??'left',settings.binding);
  console.log(JSON.stringify({id,config,settings}));
};
for(const locale of ['en-us','ar','ar-Latn','he','az-IR','pa-PK','ckb','fa','ku','syr','dv','iw','yi','ps-AF',
  'und-Arab','rhg','nqo','ff-Adlm','en-Gara','en-Hung','en-Khar','en-Sogd','en-Yezi',
  'zh-CN','zh-TW','zh-Hans-TW','zh-Hant-CN','zh-MO','zh-HK','zh-GB','ja-JP','ko','ko-KR','ko-Kore']){
  emit(locale,{locale});
  emit(locale+'-comic',{locale,comics:{}});
  emit(locale+'-vertical',{locale,layout:{writingMode:'vertical-rl'}});
}
for(const locale of ['en','ja','zh-hk','zh-Hant','ko','ar']){
  for(const [name,settings] of Object.entries({
    grid:{cjk:{grid:{enabled:true}}},
    override:{cjk:{grid:{enabled:true}},headings:{balancing:{enabled:true}},bodyText:{avoidOrphans:true,avoidWidows:true}},
    book:{comics:{readingDirection:'ltr',artDirection:'rtl'}},
    manga:{comics:{artDirection:'rtl'}},
    reverse:{direction:'rtl',page:{binding:'left'}},
    left:{direction:'ltr',page:{binding:'auto'}},
    right:{layout:{writingMode:'vertical-rl'},headings:{balancing:{enabled:true}},page:{binding:'left'}},
    off:{headings:{balancing:{enabled:false}},bodyText:{avoidOrphans:false,avoidWidows:false}},
    japan:{cjk:{region:'japan',lineBreak:'basic',compressAdjacent:false,grid:{enabled:true}}},
    mainland:{cjk:{region:'mainland',emphasis:'dots',hangingPunctuation:'allow'}},
    taiwan:{cjk:{region:'taiwan',punctuationWidth:'kaiming',latinSpacingEdge:'western'}},
    hk:{cjk:{region:'hongkong',bookTitleBrackets:[{open:'<',close:'>'}]}},
  })) emit(locale+'-'+name,{locale,...settings});
}
