// @ts-expect-error -- Node built-ins: the package compiles without @types/node.
import { existsSync as fileExists, readdirSync as readDir, readFileSync as readFile } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { NASKH, NASTALIQ, SIMPLE } from '../../measure/rtl/kashidaBuiltins.js';
import {
  compileKashidaPatterns,
  findKashidaPoints,
  kashidaPatternSet,
  useWasmKashida,
  type KashidaPatternSetName,
} from '../../measure/rtl/kashidaPatterns.js';
import { findKashidaPointsWasm } from '../../measure/rtl/wasmKashida.js';
import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';

const existsSync = fileExists as (path: URL) => boolean;
const readdirSync = readDir as (path: URL) => string[];
const readFileSync = readFile as (path: URL, enc: 'utf8') => string;

const PRESETS: readonly { name: KashidaPatternSetName; id: 0 | 1 | 2; text: string }[] = [
  { name: 'naskh', id: 0, text: NASKH },
  { name: 'simple', id: 1, text: SIMPLE },
  { name: 'nastaliq', id: 2, text: NASTALIQ },
];

/** Diverse Arabic, Persian, Urdu, Quranic, African-Arabic, ZWJ/ZWNJ, and edge words. */
const CURATED_WORDS: readonly string[] = [
  '', 'و', 'ب', 'بط', 'مبط', 'ممبط', 'مممبط', 'ممبم', 'بب', 'ببب', 'ببر', 'ببم',
  'تبين', 'مببب', 'بحه', 'مسعد', 'كلمة', 'سعي', 'به', 'لا', 'يهتم', 'سبت', 'بيبت',
  'بني', 'لب', 'بـت', 'سقتم', 'متهم', 'بسم', 'الله', 'الرحمن', 'الرحيم', 'المستقيم',
  'ٱلرَّحۡمَـٰنِ', 'ٱلۡعَـٰلَمِینَ', 'ٱلصَّـٰلِحَـٰتِ', 'مُحَمَّدٌ', 'يَسْتَغْفِرُونَ',
  'ب‌ت', 'د‍ب', 'ب‍ت', 'ب‍‌ت', 'سف', 'سف‍', 'بحه‍', 'مكتبة', 'كتاب', 'قلم', 'مدرسة',
  'پژوهش', 'گنجشک', 'چشم‌انداز', 'می‌خواهم', 'ہندوستان', 'بڑے', 'گھر', 'کچھ', 'نہیں',
  'ٻولي', 'ڢعل', 'ڧمر', 'ࢻ', 'ࢼ', 'ࢽ', 'ࢻࢼࢽ', 'بـٰـٰت', 'كـتـاب', 'word', '١٤٤٥',
  'helloـworld', 'الكتاب123العربي', 'ب😀ت', 'س😀م', 'ـ', 'ــ', 'ـٰ', 'بـٰت',
];

function collectCorpusWords(): string[] {
  const words = new Set<string>(CURATED_WORDS);
  // Synthesize systematic 2..5-letter combinations covering every rasm class and form.
  const letters = ['ا', 'ب', 'ت', 'ث', 'ج', 'ح', 'د', 'ر', 'س', 'ص', 'ط', 'ع', 'ف', 'ق', 'ك', 'گ', 'ل', 'م', 'ن', 'ه', 'ة', 'و', 'ي', 'ى', 'ے', 'ک', 'ی', 'ھ', 'ہ', 'ـ'];
  for (let i = 0; i < letters.length; i++) {
    for (let j = 0; j < letters.length; j++) {
      words.add(letters[i]! + letters[j]!);
    }
  }
  for (let i = 0; i < 600; i++) {
    const len = 3 + (i % 4);
    let w = '';
    for (let k = 0; k < len; k++) {
      w += letters[(i * 7 + k * 13 + k * k) % letters.length]!;
      if ((i + k) % 5 === 0) w += '\u064E'; // fatha
      if ((i + k) % 11 === 0) w += '\u0640\u0670'; // seat tatweel + dagger alef
    }
    words.add(w);
  }
  // Include every unique Arabic word from Alf Layla chapters when present in the workspace.
  const alfDir = new URL('../../../../../apps/web/public/presets/alf-layla/chapters/ar/', import.meta.url);
  if (existsSync(alfDir)) {
    for (const entry of readdirSync(alfDir)) {
      if (!entry.endsWith('.md')) continue;
      const content = readFileSync(new URL(entry, alfDir), 'utf8');
      for (const tok of content.split(/[\s.,;:!?()[\]{}«»"'*`_#\\/|—–-]+/)) {
        if (tok.length >= 2 && /[\u0600-\u08FF]/.test(tok)) words.add(tok);
      }
    }
  }
  return Array.from(words);
}

describe('WASM kashida pattern engine parity', () => {
  afterEach(() => {
    useWasmKashida(true);
  });

  it('compiles and exports kashida symbols in the shared WASM instance', () => {
    const inst = readyWasmInstance();
    expect(inst).not.toBeNull();
    const exp = inst!.exports as Record<string, unknown>;
    expect(typeof exp.ka_text_buf).toBe('function');
    expect(typeof exp.ka_find_points).toBe('function');
    expect(typeof exp.ka_out_ptr).toBe('function');
  });

  it('matches TypeScript bit-for-bit across all 3 built-in presets on thousands of Arabic words', () => {
    const words = collectCorpusWords();
    expect(words.length).toBeGreaterThan(1000);

    for (const preset of PRESETS) {
      // `compileKashidaPatterns` has no `presetId`, so it always runs the TS reference engine.
      const tsSet = compileKashidaPatterns(preset.text);
      const wasmSet = kashidaPatternSet(preset.name);
      expect(wasmSet.presetId).toBe(preset.id);

      for (const word of words) {
        const expected = findKashidaPoints(word, tsSet);
        const actual = findKashidaPointsWasm(word, preset.id);
        expect(actual, `preset=${preset.name} word=${JSON.stringify(word)}`).toEqual(expected);
      }
    }
  });

  it('routes built-in kashidaPatternSet through WASM and falls back cleanly when disabled', () => {
    const naskh = kashidaPatternSet('naskh');
    const sample = 'ٱلرَّحۡمَـٰنِ';
    useWasmKashida(true);
    const viaWasm = findKashidaPoints(sample, naskh);
    useWasmKashida(false);
    // Fresh set wrapper bypasses WeakMap cache to exercise the TS fallback path.
    const viaTs = findKashidaPoints(sample, { patterns: naskh.patterns, presetId: naskh.presetId });
    expect(viaWasm).toEqual(viaTs);
  });
});
