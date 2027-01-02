// Compare the saved Korean break addresses and inspect every narrow
// measure, including those too narrow for a complete word.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { paragraphCases } from './session-paragraphs.mjs';

const [reference, candidate] = process.argv.slice(2);
if (!candidate) throw Error('Usage: paragraph-pairs.mjs PACKAGE_1 PACKAGE_2');
process.env.POSTEXT_ENGINE = 'wasm';
const cases = {}, data = {};
paragraphCases(cases, data, file => readFileSync(new URL('../../' + file, import.meta.url)));
const [request] = cases.paragraphs.find(([r]) => r.language === 'ko' && r.widths[0] === 416 && !r.options.keepBreaks);
const trace = { path: 'rich', at: [27, 30] };
const lines = row => row.lines.map(l => l.text);

async function open(folder, version) {
  const pkg = JSON.parse(readFileSync(resolve(folder, 'package.json'), 'utf8'));
  assert.equal(pkg.name, 'postext');
  assert.equal(pkg.version, version);
  const load = name => import(pathToFileURL(resolve(folder, 'dist', name + '.js')));
  const api = await load('index');
  const shape = await load('shaping/index');
  await api.initLineBreaker();
  await shape.measureWithFontFiles({ onUnmeasuredFont: f => { throw Error('Unmeasured face ' + f); } });
  assert.ok(shape.noteMeasuredFace('Test', 400, 'normal', Buffer.from(data.paragraphFace)));
  api.setMeasureLanguage('ko');
  api.setHyphenationLocale('ko');
  api.setCjkComposition({ language: 'ko', keepAll: true });
  api.setCjkLineBreak('basic');
  return (text, width, keepBreaks) =>
    api.measureBlock(text, '400 16px Test', width, 22, { ...request.options, keepBreaks });
}

const old = await open(reference, '1.149.1');
const current = await open(candidate, '2.0.0');
const example = old(request.text, 416);
for (const measure of [old, current]) {
  for (const saved of [undefined, trace]) {
    const result = measure(request.text, 416, saved);
    assert.deepEqual(result.breaks, trace);
    assert.deepEqual(lines(result), lines(example));
  }
  for (const mark of ['……', '⋯⋯']) {
    assert.deepEqual(lines(measure('부산까지' + mark + '오늘', 42)), ['부산까지', mark + '오늘']);
  }
}

// U+2013 is not a two-cell stroke. In odd runs of U+2015 the final
// single mark stays with the following text. See PARAGRAPHS.md.
function changed(mark, count, width) {
  if (mark === '–') return width >= 32 && width < 32 + 8 * count;
  if (mark !== '―') return false;
  if (count === 3) return width >= 56 && width < 72;
  return count === 5 && ((width >= 40 && width < 48) || width === 72);
}

const totals = { same: 0, enDash: 0, oddBars: 0 };
for (const mark of ['…', '⋯', '—', '―', '–']) {
  for (let count = 1; count <= 5; count++) {
    const text = '부산까지' + mark.repeat(count) + '오늘';
    for (let width = 24; width <= 72; width += 2) {
      const before = lines(old(text, width));
      const result = current(text, width);
      const after = lines(result);
      const at = text + ' at ' + width;
      assert.equal(result.lines.map(l => l.hyphenated ? l.text.replace(/-$/, '') : l.text).join(''), text, at);
      assert.ok(result.lines.every(l => l.bbox.width <= width + 0.01), at);
      if (changed(mark, count, width)) {
        if (mark === '–') {
          assert.equal(before[0], '부산까', at);
          assert.ok(after[0].startsWith('부산까지'), at);
        } else if (count === 3) {
          assert.deepEqual(before, ['부산까지―――', '오늘'], at);
          assert.deepEqual(after, ['부산까지', '―――오늘'], at);
        } else if (width === 72) {
          assert.deepEqual(before, ['부산까지―――――', '오늘'], at);
          assert.deepEqual(after, ['부산까지――', '―――오늘'], at);
        } else {
          assert.deepEqual(before, ['부산까지', '―――――', '오늘'], at);
          assert.deepEqual(after, ['부산까지', '――', '―――오늘'], at);
        }
        totals[mark === '–' ? 'enDash' : 'oddBars']++;
      } else {
        assert.deepEqual(after, before, at);
        totals.same++;
      }
    }
  }
}
assert.deepEqual(totals, { same: 552, enDash: 60, oddBars: 13 });
console.log({ trace, ...totals });
