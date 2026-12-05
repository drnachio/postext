import { afterEach, describe, expect, it } from 'vitest';
import { useWasmLineBreaker } from '../../knuthPlass/index.js';
import { readyWasmBreaker } from '../../knuthPlass/wasm/engine.js';
import type { PostextConfig } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';
import { CENTRED, JUSTIFIED, RIGHT_TO_LEFT, build } from './kit.js';

// #1788: the editing layout gives the line breakers a shape of input a
// book never does, a space as wide as a run of spaces. The TypeScript
// breaker and the WebAssembly one choose the same lines for it.

installSizedStub();

afterEach(() => useWasmLineBreaker(true));

/** A small seeded generator, so a failure names its text. */
function rng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

/** `words` joined by one to four spaces, now and then a forced break or a
 *  paragraph join (one, or two with an empty paragraph between), with
 *  spaces at the end. */
function typed(words: readonly string[], seed: number): string {
  const r = rng(seed);
  let out = '';
  const count = 30 + Math.floor(r() * 90);
  for (let i = 0; i < count; i++) {
    out += words[Math.floor(r() * words.length)]!;
    const what = r();
    if (what < 0.04) out += `${' '.repeat(Math.floor(r() * 3))}\\\n`;
    else if (what < 0.08) out += `${' '.repeat(Math.floor(r() * 3))}\n\n${r() < 0.4 ? '\n\n' : ''}`;
    else out += ' '.repeat(what < 0.7 ? 1 : 2 + Math.floor(r() * 3));
  }
  return out;
}

const LATIN = ['the', 'keeper', 'walked', 'hives', 'at', 'dawn', 'lifting', 'each', 'lid', 'with', 'care', 'a', 'reading', 'frames', 'for', 'brood', 'honey', 'queen', 'before', 'flow'];
const ARABIC = ['مشى', 'النحال', 'بين', 'الخلايا', 'عند', 'الفجر', 'ورفع', 'كل', 'غطاء', 'بعناية', 'وقرأ', 'الإطارات', 'عن', 'الحضنة', 'والعسل', 'والملكة'];

describe('the two line breakers in the editing layout', () => {
  it('has the WebAssembly breaker in this environment', () => {
    expect(readyWasmBreaker()).not.toBeNull();
  });

  for (const [name, config, words] of [
    ['a justified page', JUSTIFIED.config, LATIN],
    ['a centred page', CENTRED.config, LATIN],
    ['a right-to-left page', RIGHT_TO_LEFT.config, ARABIC],
  ] as [string, PostextConfig, string[]][]) {
    it(`set the same document on ${name}, whatever was typed`, () => {
      const differ: number[] = [];
      let runs = 0;
      for (let seed = 1; seed <= 60; seed++) {
        const markdown = typed(words, seed);
        useWasmLineBreaker(true);
        const wasm = build(markdown, config);
        useWasmLineBreaker(false);
        const ts = build(markdown, config);
        if (JSON.stringify(wasm) !== JSON.stringify(ts)) differ.push(seed);
        // The texts do reach the breakers with runs in their lines.
        for (const block of ts.blocks) {
          for (const line of block.lines) {
            const segs = line.segments ?? [];
            if (segs.some((s, i) => s.kind === 'space' && segs[i + 1]?.kind === 'space')) runs++;
          }
        }
      }
      expect(differ).toEqual([]);
      expect(runs).toBeGreaterThan(60);
    });
  }
});
