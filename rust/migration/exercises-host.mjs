// Frozen exercise contracts and a composition baseline for each host kernel.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p=await load('postext');
const shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
for(const [family,filename,weight] of [['EB Garamond','EBGaramond',400],['Open Sans','OpenSans',600]]) {
  const bytes=readFileSync(new URL('../../packages/postext-cli/fonts/'+filename+'-'+weight+'.ttf',import.meta.url));
  shaping.noteMeasuredFace(family,weight,'normal',bytes);
}
const config={layout:{layoutType:'single'},exercises:{digital:{passingScore:60}}};
const samples=[
  ['choice','Choose.\n\n1. Which one flies?\n   - [ ] A dog\n   - [x] A bird\n2. Colours?\n   - [x] Red\n   - [x] Blue\n   - [ ] Dog'],
  ['single','True or false?\n\n- [x] Leaves are green.'],
  ['truefalse','Tick.\n\n- [x] Fire is hot.\n- [ ] Snow is hot.','type=tf'],
  ['gaps','Complete.\n\n1. Sky is [[blue|azure]].\n2. Leaves make [[food]].\n\n:::hint\nLight.\n:::\n\n:::solution\nFrom the sun.\n:::','type=blanks #colors title="Color"'],
  ['mark','Circle.\n\nA [[blue]] house with [[red]] windows.','type=mark'],
  ['open','What is a tree?\n\nDescribe it.\n\n:::solution\nA plant.\n:::','type=open'],
  ['match','Match.\n\n- Day -> Sun\n- Night → Moon\n- Spring -> Rain'],
  ['order','Order.\n\n1. First\n2. Second\n3. Third','type=order'],
  ['scramble','Read.\n\n- I / have / a cat\n- The sky is blue','type=scramble'],
  ['sort','Group.\n\n- Red: apple, cherry\n- Yellow: banana, lemon','type=sort'],
  ['arithmetic','Calculate.\n\n- 12 + 15 =\n- 9 × 3','type=arithmetic'],
  ['wordsearch','Find.\n\n- CAT\n- DOG\n- BIRD','type=wordsearch'],
  ['crossword','Fill.\n\n- CAT: A pet\n- RAT: A rodent\n- CAR: Transport','type=crossword'],
  ['pairs','Find a [[tree]].\n:::\n\n:::exercise\nWhich?\n\n- [x] A\n- [ ] B'],
  ['empty','Write an essay.'],
  ['extras','1. [[blue|indigo]]\n2. [[nine|9]]','type=gaps #colors',{exercises:{digital:{keys:'omit',maxChecks:3,showSolution:'never'}}}],
  ['letters','- [x] Leaf\n- [ ] Root','type=choice',{locale:'es',exercises:{edition:'teacher'}}],
  ['plain','1. A [[cat]].\n2. A [[dog]].','type=gaps',{exercises:{digital:{interactive:false}}}],
  ['choose-gap','Select [[red|green|blue]] and [[one|two]].','type=choice'],
];
const inputs=samples.map(([name,body,attrs,cfg])=>({
  name,markdown:'# Nature\n\n:::exercise'+(attrs?' {'+attrs+'}':'')+'\n'+body+'\n:::',config:{...config,...cfg}
}));
const build=input=>p.buildDocument({markdown:input.markdown},input.config);
const cases=inputs.map(input=>{
  const doc=build(input);
  const {exercises,exerciseDigital}=doc;
  const digital=p.exerciseDataOf(doc);
  return {...input,exercises,exerciseDigital,points:(exercises??[]).map(e=>p.exercisePoints(e)),public:digital?.exercises??null};
});
const ms=[];
for(let i=0;i<106;i++){
  const start=performance.now();
  const doc=build(inputs[i%4]);
  const data=p.exerciseDataOf(doc);
  const t=performance.now()-start;
  assert.ok(data?.exercises?.length);
  if(i>=5)ms.push(t);
}
ms.sort((a,b)=>a-b);
console.log(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),node:process.version,
  measures:{unit:'ms',warmup:5,n:101,p50:ms[50],p95:ms[95],p99:ms[99]},cases},null,2));
