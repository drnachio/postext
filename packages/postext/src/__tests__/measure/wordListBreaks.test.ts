import { describe, it, expect, beforeAll } from 'vitest';
import { buildDocument, defaultResourceTypes, hyphenationFallbackOf, isUnhyphenatedLanguage, stringsFor } from '../../index.js';
import type { PostextConfig } from '../../types.js';
import { loadWordLists, withWordListPieces, wordListBreaks, wordListReady, wordListNotices, unpackWordList, listBoundaries, hasWordListScript, wordListScriptsIn, contentNeedsWordLists } from '../../measure/wordLists/index.js';
import { cutsBetweenGraphemes } from '../../measure/graphemes.js';
import { installSizedStub } from '../vertical/stub.js';

// Thai, Lao, Khmer and Myanmar (#2015): no space between words, so a line
// breaks between the words of ICU's word lists.
installSizedStub();

/** The words of `text` cut at `breaks`. */
const cut = (text: string, breaks: readonly number[]): string[] => {
  const out: string[] = [];
  let from = 0;
  for (const at of breaks) { out.push(text.slice(from, at)); from = at; }
  out.push(text.slice(from));
  return out;
};

// Article 1 of the Universal Declaration of Human Rights in Thai (the UN's
// translation, which may be reproduced freely).
const ARTICLE_1 = 'มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิ ต่างมีเหตุผลและมโนธรรม และควรปฏิบัติต่อกันด้วยเจตนารมณ์แห่งภราดรภาพ';

beforeAll(async () => {
  await loadWordLists();
});

describe('word lists (#2015)', () => {
  it('loads the four lists, each with its notice', () => {
    for (const s of ['thai', 'lao', 'khmer', 'myanmar'] as const) expect(wordListReady(s)).toBe(true);
    const notices = wordListNotices();
    expect(notices.thai).toContain('Unicode');
    expect(notices.lao).toContain('Brian Eugene Wilson');
    expect(notices.myanmar).toContain('LeRoy Benjamin Sharon');
  });

  it('unpacks a front-coded list', () => {
    // Codes 0–1 are shared lengths ('!' and '"'), then the letters a, b, c.
    const list = unpackWordList({ NOTICE: '', ALPHABET: 'abc', PREFIX: 2, WORDS: '!#$"%', LONGEST: 2 });
    expect([...list.words]).toEqual(['ab', 'ac']);
  });

  it('finds the words of a Thai sentence', () => {
    const word = 'มนุษย์ทั้งหลายเกิดมามีอิสระ';
    expect(cut(word, wordListBreaks(word))).toEqual(['มนุษย์', 'ทั้ง', 'หลาย', 'เกิด', 'มา', 'มี', 'อิสระ']);
  });

  it('finds Lao, Khmer and Myanmar words', () => {
    expect(cut('ພາສາລາວ', wordListBreaks('ພາສາລາວ'))).toEqual(['ພາສາ', 'ລາວ']);
    expect(wordListBreaks('မြန်မာစာ').length).toBeGreaterThan(0);
    // Khmer: never after the coeng that stacks the next consonant.
    const khmer = 'ការទទួលស្គាល់សេចក្ដីថ្លៃថ្នូរ';
    expect(wordListBreaks(khmer).length).toBeGreaterThan(1);
    for (const at of wordListBreaks(khmer)) expect(khmer.charCodeAt(at - 1)).not.toBe(0x17d2);
  });

  it('keeps a repetition mark with its word', () => {
    expect(cut('ทุกๆคน', wordListBreaks('ทุกๆคน'))).toEqual(['ทุกๆ', 'คน']);
  });

  it('never breaks before a mark or after a vowel written before its consonant', () => {
    for (const at of wordListBreaks(ARTICLE_1.replace(/ /g, ''))) {
      const text = ARTICLE_1.replace(/ /g, '');
      expect(/\p{M}/u.test(text[at]!)).toBe(false);
      expect(text.charCodeAt(at - 1) >= 0x0e40 && text.charCodeAt(at - 1) <= 0x0e44).toBe(false);
    }
    // Letters no word takes stay together, broken on either side.
    const list = { words: new Set(['กา']), longest: 2, notice: '' };
    expect(listBoundaries('กาขขกา', 0, 6, list)).toEqual([2, 4]);
  });

  it('breaks where the runtime segmenter does (the same ICU lists)', () => {
    const segmenter = new Intl.Segmenter('th', { granularity: 'word' });
    let ours = 0;
    let shared = 0;
    for (const word of ARTICLE_1.split(' ')) {
      const icu = new Set([...segmenter.segment(word)].map((s) => s.index));
      for (const at of wordListBreaks(word)) {
        ours++;
        if (icu.has(at)) shared++;
      }
    }
    expect(ours).toBeGreaterThan(20);
    expect(shared / ours).toBeGreaterThan(0.95);
  });

  it('breaks after a Khmer khan where the text goes on', () => {
    const text = 'ខ្មែរ។ខ្មែរ';
    expect(wordListBreaks(text)).toContain(6);
  });

  it('tells the scripts apart', () => {
    expect(hasWordListScript('abc ภาษา')).toBe(true);
    expect(hasWordListScript('हिन्दी 123')).toBe(false);
    expect([...wordListScriptsIn('ไทย ລາວ ខ្មែរ မြန်မာ')]).toEqual(['thai', 'lao', 'khmer', 'myanmar']);
    expect(contentNeedsWordLists({ markdown: 'ภาษาไทย' })).toBe(false);
  });

  it('cuts the words of a design text into the pieces a line may end between', () => {
    expect(withWordListPieces(['ปฏิญญาสากล', ' ', 'abc'])).toEqual(['ปฏิญญา', 'สากล', ' ', 'abc']);
  });

  it('never cuts an overlong word after a leading vowel or a coeng', () => {
    expect(cutsBetweenGraphemes('เกิด', 1)).toBe(false);
    expect(cutsBetweenGraphemes('ក្ស', 2)).toBe(false);
  });
});

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (textAlign: 'left' | 'justify' = 'left'): PostextConfig => ({
  locale: 'th',
  page: { width: pt(200), height: pt(800), dpi: 72, margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: { fontSize: pt(20), lineHeight: pt(30), textAlign, firstLineIndent: pt(0) },
});
const linesOf = (markdown: string, c: PostextConfig): string[] =>
  buildDocument({ markdown }, c).blocks.filter((b) => b.type === 'paragraph').flatMap((b) => b.lines.map((l) => l.text));

describe('Thai lines (#2015)', () => {
  const boundaries = new Set<string>();
  beforeAll(() => {
    for (const word of ARTICLE_1.split(' ')) for (const piece of cut(word, wordListBreaks(word))) boundaries.add(piece);
  });

  for (const textAlign of ['left', 'justify'] as const) {
    it(`breaks a ${textAlign} paragraph between words, never inside one`, () => {
      const lines = linesOf(ARTICLE_1, config(textAlign));
      expect(lines.length).toBeGreaterThan(5);
      expect(lines.join(' ').replace(/ /g, '')).toBe(ARTICLE_1.replace(/ /g, ''));
      // Every line ends after a whole word, and the next opens one.
      for (const line of lines.slice(0, -1)) {
        const last = line.split(' ').pop()!;
        expect(cut(last, wordListBreaks(last)).every((w) => boundaries.has(w))).toBe(true);
      }
      for (const line of lines) expect(/^\p{M}/u.test(line)).toBe(false);
    });
  }

  it('breaks before a bold word that touches the text before it', () => {
    const lines = linesOf('มนุษย์ทั้งหลาย**เกิดมามีอิสระ**และเสมอภาคกันในเกียรติศักดิ์และสิทธิ', config());
    expect(lines.join('')).toBe('มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิ');
    expect(lines[0]).toBe('มนุษย์ทั้งหลาย');
  });

  it('sets Thai, Lao, Khmer and Myanmar without hyphenation and without a fallback warning', () => {
    for (const tag of ['th', 'lo', 'km', 'my', 'th-TH']) {
      expect(isUnhyphenatedLanguage(tag)).toBe(true);
      expect(hyphenationFallbackOf(tag)).toBeUndefined();
    }
    const doc = buildDocument({ markdown: ARTICLE_1 }, config());
    expect((doc.warnings ?? []).some((w) => (w.kind as string) === 'hyphenationFallback')).toBe(false);
  });

  it('names figures and tables in the four languages', () => {
    expect(defaultResourceTypes('th').find((t) => t.id === 'figure')!.shortLabel).toBe('ภาพที่');
    expect(defaultResourceTypes('lo').find((t) => t.id === 'table')!.name).toBe('ຕາຕະລາງ');
    expect(defaultResourceTypes('km').find((t) => t.id === 'figure')!.name).toBe('រូបភាព');
    expect(defaultResourceTypes('my').find((t) => t.id === 'table')!.name).toBe('ဇယား');
    expect(stringsFor).toBeTypeOf('function');
  });
});
