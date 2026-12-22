// Compare the standalone rule and the full, ordered configuration findings.
// Supply --editions with unmodified project-host.mjs output and/or --flows
// with any number of inputs.ndjson files from the composition corpus.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../../packages/postext-cli/package.json', import.meta.url));
const p = await import(pathToFileURL(require.resolve('postext')));
assert.equal(p.activeEngineKind(), process.env.POSTEXT_ENGINE);
const args = process.argv.slice(2);
const measure = args.includes('--measure');
function emit(key, config, metadata = {}, texts, timed = false) {
  function classify() {
    const rule = p.contentInConfigRule(config, { metadata });
    return texts.map(rule);
  }
  const verdicts = texts && classify();
  const findings = p.collectConfigWarnings(config, { metadata }).filter(w => w.kind === 'contentInConfig');
  const messages = findings.map(w => p.formatWarning(w));
  const ms = [];
  if (timed && measure) {
    for (let i = -10; i < 301; i++) {
      const start = performance.now();
      const actual = classify();
      const elapsed = performance.now() - start;
      if (i >= 0) ms.push(elapsed);
      assert.deepEqual(actual, verdicts);
    }
  }
  console.log(JSON.stringify({ key, config, metadata, texts, verdicts, findings, messages, ms }));
}

const texts = [
  '', '• … ★', '{page} of {totalPages}', '{heading.text} · {title} — {author}',
  '{0} {–} {unknown.tag-name} {i.0} {A._} {a.-} {a.b.c} {a b} {é} {ad2}',
  'This{page}is{number}content.', '{{literal }} {word} {{page}}', '{word{page}} tail',
  'finish {partial', '}}quoted {{ braces', 'Soft\\nbreaks\nhard\tbreaks',
  'one\ufefftwo\u00a0three', 'first\u0085second third', 'A · b', 'a: b, c!',
  'a'.repeat(24), 'a'.repeat(25), 'postext.dev 4.0 beta',
  '① Ｔｈｅ 　한 ごはん', 'ΑΛΟΣ, ΩΡΑ. ΤΩΡΑ', 'नमस्ते दुनिया नमस्ते',
  '소설에서 읽은 단어', '一二三四五六七八', '一二三四五六七八九', '一二三四五六七八・',
  'こころ夏目漱石こころ第{number}章', 'ความงามของภาษา', 'カタカナであそぼう',
  'Water cycle water cycle label', 'A Water Cycle · Water Cycle, Edition',
  'WATER cycle water', 'Sun Sun Sun Sun', 'River water Rivers',
  'Alice · Bob · 1984 · true · Press', 'A day in the country', '𝕬 perfect ﬁeld',
  '\u0301one\u0301, two\u0300 three', 'ابتسم للحياة اليوم', '© 2026 Jane Doe',
  '🎨 '.repeat(16) + 'This is a very long caption.',
];
const placement = { anchor: { to: 'container', edge: 'top-left' } };
const slot = (...values) => ({ elements: values.map((content, i) => ({
  kind: 'text', content, id: 't' + i, placement, fontSize: { value: 9, unit: 'pt' },
})) });
const words = slot('A story about three rivers', '{page}', 'This is another sentence.');
const more = { ...words, elements: [{ kind: 'rule', id: 'rule', placement, direction: 'horizontal', thickness: { value: 1, unit: 'pt' }, content: 'This is a line.' }, ...words.elements] };
const owners = {
  header: slot(...texts),
  footer: more,
  headings: { levels: [{ advancedDesign: { slot: words } }, {}, { advancedDesign: { slot: more } }] },
  headingStyles: [
    { id: 'alpha', advancedDesign: { slot: more }, header: words, footer: words },
    { id: '', header: more }, { id: 'alpha', footer: words },
  ],
  pageTemplates: [{
    id: 'sheet', decoration: words, footer: more,
    variants: { verso: { decoration: more, header: words }, recto: { header: more, footer: words } },
  }],
  parts: { design: words, versoDesign: more },
  toc: { parts: { design: words } },
  calloutStyles: [{ id: 'box', design: { slot: words } }],
};
const metadata = {
  title: 'Water Cycle', subtitle: 'A Water Cycle', author: ['Alice', 'Bob', 1984, true],
  publisher: 'Press', keywords: 'A day in the country',
};
const allow = [' Sun ', 'water', '  ', 'こころ', '夏目漱石', 'Water Cycle', '①', 'postext.dev', '𝕬', 'Water'];
emit('design/owners', { ...owners, htmlViewer: { overrides: owners } }, {}, texts);
for (const [name, settings, fields] of [
  ['default', {}], ['front', {}, metadata], ['metadata', { allow }, metadata],
  ['off', { enabled: false }], ['zero', { maxWords: 0, maxChars: 0 }],
  ['short', { maxWords: 4, maxChars: 3 }], ['high', { maxWords: 100, maxChars: 500 }],
  ['invalid', { maxWords: 1.5, maxChars: -1, enabled: 0, allow: [42, null, 'Sun'] }],
  ['typed', { maxWords: '1', maxChars: false, allow: 'Edition' }],
  ['repeat', { allow: ['Sun', 'Water', 'Water Cycle'] }],
]) {
  emit('design/' + name, { header: slot(...texts), checks: { contentInConfig: settings } }, fields, texts, name === 'metadata');
}
const edition = args.indexOf('--editions');
if (edition !== -1) {
  for (const line of readFileSync(args[edition + 1], 'utf8').trimEnd().split('\n')) {
    const { file, request, config } = JSON.parse(line);
    emit(['edition', file, request], config);
  }
}
const flows = args.indexOf('--flows');
if (flows !== -1) {
  for (const [i, path] of args.slice(flows + 1).entries()) {
    for (const line of readFileSync(path, 'utf8').trimEnd().split('\n')) {
      const { key, config } = JSON.parse(line);
      emit(['flow', i, key], config);
    }
  }
}
