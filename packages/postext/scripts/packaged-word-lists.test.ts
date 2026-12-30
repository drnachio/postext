// Compare the executable that a consumer gets to the checkout's reader.
// Disable the reference's WASM accelerator so the two paths are independent.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, it } from 'vitest';
import * as packaged from '../dist/index.js';
import * as reference from '../src/measure/wordLists/index.js';

import { WORDS as thai } from '../src/measure/wordLists/data/thai.js';
import { WORDS as lao } from '../src/measure/wordLists/data/lao.js';
import { WORDS as khmer } from '../src/measure/wordLists/data/khmer.js';
import { WORDS as myanmar } from '../src/measure/wordLists/data/myanmar.js';

const samples = [
  'มนุษย์ทั้งหลายเกิดมามีอิสระ', 'ทุกๆคน', 'ภาษาไทยเป็นภาษาที่สวยงาม',
  'ພາສາລາວ', 'ພາສາລາວເປັນພາສາ',
  'ការទទួលស្គាល់សេចក្ដីថ្លៃថ្នូរ', 'សួស្តីពិភពលោក',
  'မြန်မာစာ', 'မြန်မာနိုင်ငံ', 'မြန်မာဘာသာစကား',
];

it('warms only the requested lists and reports the original ICU notices', async () => {
  expect(packaged.wordListNotices()).toEqual({});
  const content = { markdown: samples[0]!, resources: { labels: ['ພາສາລາວ'] } };
  expect(packaged.contentNeedsWordLists(content)).toBe(true);
  await Promise.all([packaged.loadContentWordLists(content), packaged.loadWordLists(['thai', 'thai'])]);
  expect(packaged.contentNeedsWordLists(content)).toBe(false);
  expect(Object.keys(packaged.wordListNotices()).sort()).toEqual(['lao', 'thai']);
  expect(packaged.wordListReady('myanmar')).toBe(false);
  await Promise.all([packaged.loadWordLists(), reference.loadWordLists()]);
  expect(packaged.wordListNotices()).toEqual(reference.wordListNotices());
});

it('preserves UTF-16 boundaries across words, scripts, marks, joiners and surrogate pairs', async () => {
  await Promise.all([packaged.loadWordLists(), reference.loadWordLists()]);
  reference.useWasmWordSeg(false);
  try {
    for (const left of samples) for (const right of samples) {
      for (const middle of ['', '\u200c', '\u200d', '។', '៕', '၊', '။', '๚', '๛', '🪶', ' Test ']) {
        const word = '📖' + left + middle + right;
        expect(packaged.wordListBreaks(word), word).toEqual(reference.wordListBreaks(word));
      }
    }
  } finally {
    reference.useWasmWordSeg(true);
  }
});

it('does not ship a second dictionary inside a JavaScript chunk', () => {
  const dist = fileURLToPath(new URL('../dist/', import.meta.url));
  const chunks = readdirSync(dist, { recursive: true, encoding: 'utf8' })
    .filter(name => name.endsWith('.js')).map(name => readFileSync(join(dist, name), 'utf8'));
  for (const script of reference.WORD_LIST_SCRIPTS) {
    const words = { thai, lao, khmer, myanmar }[script];
    expect(words.length).toBeGreaterThan(128);
    expect(chunks.some(js => js.includes(words.slice(0, 128))), script).toBe(false);
  }
});
