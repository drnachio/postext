// Character grid geometry before paragraph and exercise composition.
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { createInterface } from 'node:readline';
import assert from 'node:assert/strict';
const require = createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
const host=p.activeEngineKind();
assert.equal(host,process.env.POSTEXT_ENGINE);
const configs=[];
for(const [layoutType,sideColumnPercent] of [['single'],['double'],['multiple'],['oneAndHalf',26.5],['oneAndHalf',42]]){
  for(const writingMode of ['horizontal-tb','vertical-rl']){
    for(const fixed of [false,true]){
      configs.push({locale:'zh-Hans',page:{dpi:150,width:{value:212,unit:'mm'},height:{value:290,unit:'mm'},margins:{top:{value:20,unit:'mm'},right:{value:17,unit:'mm'},left:{value:18,unit:'mm'},bottom:{value:20,unit:'mm'}}},
        layout:{layoutType,columnCount:3,writingMode,sideColumnPercent,gutterWidth:{value:1.55,unit:'em'}},
        bodyText:{fontSize:{value:10.5,unit:'pt'},lineHeight:{value:1.75,unit:'em'}},
        cjk:{grid:{enabled:true,...fixed?{charsPerLine:21,linesPerPage:'75'}:{}}}});
    }
  }
}
for await(const line of createInterface({input:process.stdin})){
  if(!line.includes('charsPerLine')&&!line.includes('linesPerPage'))continue;
  const {config}=JSON.parse(line);
  if(!config?.cjk?.grid?.enabled)continue;
  const {locale,page,bodyText:{fontSize,lineHeight},layout,cjk}=config;
  configs.push({locale,page,bodyText:{fontSize,lineHeight},layout,cjk});
}
const cases=configs.map(config=>({config,geometry:p.cjkGridGeometry(config)}));
const times=[];
let used=0;
for(let i=0;i<111;++i){
  const at=performance.now();
  for(const cfg of configs)used+=p.cjkGridGeometry(cfg).linesPerPage;
  if(i>=10)times.push(performance.now()-at);
}
assert.ok(used>0);
times.sort((a,b)=>a-b);
process.stdout.write(JSON.stringify({version:p.POSTEXT_VERSION,cases,timing:{host,trials:times.length,p50:times[50],p95:times[95],p99:times[99]}}));
