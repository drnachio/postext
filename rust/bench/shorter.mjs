// Real 1.x input arrays for a shorter setting, plus nonuniform and
// hostile controls. Run pnpm --dir packages/postext run build:reference first.
import { deepStrictEqual, ok } from 'node:assert';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { kpLine } from '../../packages/postext-cli/scripts/kpCorpus.ts';
import { computeBreakpointsTs } from '../../packages/postext/src/knuthPlass/breakpoints.ts';

const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const pkg = id => import(pathToFileURL(require.resolve(id)).href);
const p = await pkg('postext'), fonts = await pkg('postext/shaping');
await fonts.measureWithFontFiles({});
for (const [family, weights] of [['EB Garamond', [400, 700]], ['Open Sans', [400, 600, 700]]]) {
  for (const weight of weights) {
    const file = new URL('../../packages/postext-cli/fonts/' + family.replace(' ', '') + '-' + weight + '.ttf', import.meta.url);
    fonts.noteMeasuredFace(family, weight, 'normal', readFileSync(file));
  }
}

const reference = 'Handwriting typography internationalization biographies necessarily demonstrates publication and monographs. ';
let index = 0;
function record(name, items, options, expected) {
  const result = computeBreakpointsTs(items, options);
  if (expected) deepStrictEqual(result, expected, name);
  console.error(index++, name, items.length, options.looseness, result.length);
  console.log(kpLine(items, options, result));
}

function paragraph(name, markdown, bodyText = {}) {
  const seen = new Set();
  globalThis.__postextKpTap = (items, options, breaks) => {
    const row = kpLine(items, options, breaks);
    if (!seen.has(row)) {
      record(name + '-' + seen.size, items, options, breaks);
      seen.add(row);
    }
  };
  try {
    p.buildDocument({ markdown }, { locale: 'en', bodyText });
  } finally {
    delete globalThis.__postextKpTap;
  }
  ok(seen.size > 0, `${name}: no 1.x calls captured. Run pnpm --dir packages/postext run build:reference`);
}

paragraph('reference', reference.repeat(8).trim());
paragraph('ragged', reference.repeat(5).trim(), { textAlign: 'left', runtMinCharacters: 120 });
paragraph('short', 'When **books** arrive, the last words of each line still keep their own weight and rhythm.', {runtMinCharacters: 60});

function repeated(count) {
  const items = [];
  for (let i = 0; i < count; i++) {
    if (i) items.push({ type:'glue', sourceIndex:i, width:4, stretch:4, shrink:1 });
    items.push({ type:'box', sourceIndex:i, text:'river', chars:5, width:20 });
  }
  items.push({ type:'glue', sourceIndex:-1, width:0, stretch:Number.MAX_SAFE_INTEGER, shrink:0 },
    { type:'penalty', sourceIndex:-1, width:0, penalty:-10000, flagged:false });
  return items;
}
const params = { lineWidth: () => 171, lineWidthUniformFrom: 0, normalSpaceWidth: 4, maxStretchRatio: 2,
  minShrinkRatio: .75, runtPenalty: 1000, runtMinWidth: 34, looseness: -1 };
for (const count of [16, 32, 64, 128, 256, 512]) record('repeat-' + count, repeated(count), params);
for (const [name, overrides] of [
  ['obstacle', { lineWidth: i => [45, 70, 125][i] ?? 171, lineWidthUniformFrom:3 }],
  ['ragged-track', { raggedStretch:18, trackingPerChar:.14 }],
  ['fixed', { fixedBreaks:[9, 21], avoidHyphenAtLines:[3, 5] }],
  ['no-fit', { lineWidth:()=>5 }],
  ['two-shorter', { looseness:-2 }],
  ['no-stretch', { maxStretchRatio:1, normalSpaceWidth:0 }],
  ['stacks', { stacks:{ minChars:2, demerits:1000 } }],
]) record(name, repeated(80), { ...params, ...overrides });
