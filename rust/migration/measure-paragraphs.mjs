// Standalone public measurement, before a page, frame or book exists.
// Record to a *new* file with --reference --out path. Compare a built
// package with --before path [--out path]. Never update the controls.
import { extendedCases, scriptCases, settingsCases } from './paragraph-controls.mjs';
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const { values } = parseArgs({
  options: {
    scripts: { type: 'boolean' },
    settings: { type: 'boolean' },
    extended: { type: 'boolean' },
    reference: { type: 'boolean' },
    out: { type: 'string' },
    before: { type: 'string' },
    rounds: { type: 'string', default: '10' },
    dist: { type: 'string' },
  },
});
const root = fileURLToPath(new URL('../../packages/', import.meta.url));
const dir = values.dist ?? (values.reference ? process.env.POSTEXT_LETTER_DIST : join(root, 'postext/dist'));
assert.ok(dir, 'set POSTEXT_LETTER_DIST to the reference dist');
const load = (name) => import(pathToFileURL(resolve(dir, name + '.js')));
const api = await load('index');
const shape = await load('shaping/index');
await api.initLineBreaker();
await shape.measureWithFontFiles({
  onUnmeasuredFont: (font) => {
    throw Error('missing font ' + font);
  },
});
for (const face of ['400', '400i', '700', '700i']) {
  assert.ok(
    shape.noteMeasuredFace(
      'EB Garamond',
      parseInt(face, 10),
      face.endsWith('i') ? 'italic' : 'normal',
      readFileSync(join(root, 'postext-cli/fonts', 'EBGaramond-' + face + '.ttf')),
    ),
  );
}
const fonts = ['400', '700', 'italic 400', 'italic 700'].map((w) => w + ' 16px "EB Garamond"');
const span = (text, bold = false, italic = false, more = {}) => ({ text, bold, italic, ...more });
// Keep the initial 192 cases independent of the additional controls.
assert.ok([values.extended, values.settings, values.scripts].filter(Boolean).length <= 1, 'select one control set');
const sample = values.extended ? extendedCases(span) : {
  prose: [
    span('Brief words. ', true),
    span('The train left Paris after lunch and arrived in '),
    span('Madrid', false, true),
    span(' the next morning.'),
  ],
  compound: [
    span('Every '),
    span('well-known', true),
    span(' truth deserves a second reading. The long-awaited follow-up included cross-references.'),
  ],
  accents: [
    span('Vérifier le café. '),
    span('An in\u00adter\u00adna\u00adtional office', false, true),
    span(' keeps a file for every type of currency, tariff, and transaction.'),
  ],
  labels: [
    span('See '),
    span('the table', false, false, { href: 'https://example.org/a' }),
    span(' on page 12 and '),
    span('note', true, true),
    span(' the narrow columns and the varying space between lines.'),
  ],
};
const justify = { textAlign: 'justify', optimal: true, hyphenate: true, maxStretchRatio: 2.5, minShrinkRatio: 0.6 };
const modes = {
  left: {},
  centred: { textAlign: 'center', firstLineIndentPx: 12 },
  justify,
  ragged: { textAlign: 'left', hyphenate: true, hyphenationZonePx: 16 },
  hanging: { ...justify, firstLineIndentPx: 16, hangingIndent: true },
  spaced: { ...justify, letterSpacingPx: 0.25, wordSpacingPx: 1.5 },
  inset: { ...justify, lineInsets: [{ fromLine: 0, toLine: 1, startInsetPx: 6, endInsetPx: 12 }] },
  narrow: { ...justify, lineIndentsPx: [4, 8, 0], restWidths: [{ fromLine: 2, maxWidthPx: 105 }] },
};
const register = (family, folder, weight) => {
  const fontsDir = process.env.POSTEXT_NAMED_FONTS;
  assert.ok(fontsDir, 'set POSTEXT_NAMED_FONTS for --scripts');
  const bytes = readFileSync(join(fontsDir, folder, weight + '-normal.ttf'));
  assert.ok(shape.noteMeasuredFace(family, weight, 'normal', bytes));
};
const cases = values.scripts
  ? scriptCases(api, span, justify, register)
  : values.settings
  ? settingsCases(api, fonts, span, justify)
  : [];
if (!values.settings && !values.scripts) {
  for (const [name, spans] of Object.entries(sample)) {
    const text = spans.map((s) => s.text).join('');
    for (const [mode, options] of Object.entries(modes)) {
      for (const width of [112, 163, 246]) {
        const id = [name, mode, width].join('/');
        cases.push(['plain/' + id, () => api.measureBlock(text, fonts[0], width, 20, options)]);
        cases.push(['rich/' + id, () => api.measureRichBlock(spans, ...fonts, width, 20, options)]);
      }
    }
  }
}
const results = Object.fromEntries(cases.map(([id, run]) => [id, run()]));
if (values.out) writeFileSync(values.out, JSON.stringify(results), { flag: 'wx' });
function same(a, b) {
  if (typeof a === 'number' && typeof b === 'number') return Math.abs(a - b) < 1e-6;
  if (a === b) return true;
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return false;
  return Array.from(new Set([...Object.keys(a), ...Object.keys(b)])).every((k) => same(a[k], b[k]));
}
if (values.before) {
  const old = JSON.parse(readFileSync(values.before, 'utf8'));
  assert.deepEqual(Object.keys(results), Object.keys(old));
  let lines = 0, boxes = 0, all = 0;
  const pick = (b, k) => b.lines.map((l) => l[k]);
  for (const [key, next] of Object.entries(results)) {
    const prev = old[key];
    const text = same(pick(prev, 'text'), pick(next, 'text'));
    const geometry = same(pick(prev, 'bbox'), pick(next, 'bbox'));
    const whole = same(prev, next);
    lines += text;
    boxes += geometry;
    all += whole;
    if (!whole) console.log(key, !text ? 'breaks' : !geometry ? 'geometry' : 'other');
  }
  console.log(`${cases.length} paragraphs, ${lines} same lines, ${boxes} same boxes, ${all} equal`);
  if (all !== cases.length) process.exitCode = 1;
}

for (const kind of ['plain', 'rich']) {
  const list = cases.filter(([id]) => id.startsWith(kind + '/'));
  const ms = [];
  for (let i = 0; i < Number(values.rounds); i++) {
    for (const [id, run] of list) {
      const t = performance.now();
      const value = run();
      ms.push(performance.now() - t);
      assert.ok(value.lines.length || id.split('/')[1] === 'blank', id);
    }
  }
  if (!ms.length) continue;
  ms.sort((a, b) => a - b);
  const at = (p) => ms[Math.ceil(p * ms.length) - 1].toFixed(4);
  console.log(kind, ms.length, 'calls in ms (p50, p95, p99)', at(.5), at(.95), at(.99));
}
