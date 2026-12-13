import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../index.js';
import type { ContentBlock } from '../../parse/index.js';
import { parseMarkdown } from '../../parse/index.js';
import type { OutlineEntry, PostextConfig } from '../../types.js';
import type { VDTDocument, VDTLine } from '../../vdt.js';
import { resolveCjkConfig, stripCjkDefaults } from '../../defaults/text/cjk.js';
import { composesAsCjk } from '../../measure/cjk/cjkCompose.js';
import { defaultResourceTypes } from '../../defaults/resources/resourceTypes.js';
import { defaultTableContinuationStrings } from '../../defaults/resources/tableStyle.js';
import { defaultCrossRefStrings } from '../../pipeline/references/crossRefs.js';
import { defaultBibliographyTitle } from '../../pipeline/references/citations/process.js';
import { exerciseWords } from '../../defaults/boxes/exercises.js';
import { DOCUMENT_LANGUAGES, isCjkLanguage, stringsKeyOf } from '../../hyphenation/locale.js';
import { expandIndexDirectives } from '../../pipeline/contents/indexDirective.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { installSizedStub } from '../vertical/stub.js';

// Korean (#2013): word-spaced text broken at its spaces (keep-all, the
// default of a Korean document) or between syllables too (`normal`), never
// with a closing mark at a line start, justified in its word spaces; and
// the built-in strings. The stub measures hangul and full-width marks 1 em
// (20 px), a space ¼ em (5 px), Latin letters and marks ½ em.
installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });
/** 72 dpi, 20 px text, a measure of `chars` hangul. */
const config = (cjk: PostextConfig['cjk'] = {}, chars = 8, extra: Partial<PostextConfig> = {}, locale = 'ko'): PostextConfig => ({
  locale,
  page: { width: pt(chars * 20 + 40), height: pt(2000), dpi: 72, margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: { fontSize: pt(20), lineHeight: pt(30), textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
  cjk,
  ...extra,
});

const paragraphLines = (doc: VDTDocument): VDTLine[] => doc.blocks.filter((b) => b.type === 'paragraph').flatMap((b) => b.lines);
const linesOf = (md: string, c: PostextConfig): string[] => paragraphLines(buildDocument({ markdown: md }, c)).map((l) => l.text);

/** Whether every line of `lines` starts and ends at a word boundary of
 *  `text`: no break inside an 어절. */
const wordsWhole = (text: string, lines: string[]): boolean => {
  const words = new Set(text.split(' '));
  return lines.every((l) => l.trim().split(' ').every((w) => words.has(w)));
};

const SAMPLE = '대한민국은 민주공화국이다. 대한민국의 주권은 국민에게 있고, 모든 권력은 국민으로부터 나온다. 대한민국의 국민이 되는 요건은 법률로 정한다.';

describe('Korean line breaking (#2013)', () => {
  it('sets a Korean paragraph word by word, not with the CJK composer', () => {
    expect(composesAsCjk(SAMPLE)).toBe(false);
    // Hanja-heavy text is still composed.
    expect(composesAsCjk('大韓民國은民主共和國이다')).toBe(true);
    // Chinese and Japanese are untouched.
    expect(composesAsCjk('天地玄黄 宇宙洪荒')).toBe(true);
  });

  it('keeps every 어절 whole by default', () => {
    const lines = linesOf(SAMPLE, config());
    expect(lines.length).toBeGreaterThan(3);
    expect(wordsWhole(SAMPLE, lines)).toBe(true);
    expect(lines.join(' ').replace(/\s+/g, ' ').trim()).toBe(SAMPLE);
    expect(linesOf('나는 학교에 갑니다', config({}, 5))).toEqual(['나는', '학교에', '갑니다']);
  });

  it('breaks between syllables with wordBreak: normal (break-all)', () => {
    const lines = linesOf(SAMPLE, config({ wordBreak: 'normal' }));
    expect(wordsWhole(SAMPLE, lines)).toBe(false);
    expect(linesOf('나는 학교에 갑니다', config({ wordBreak: 'normal' }, 5))[0]).toBe('나는 학교');
    // keep-all written out is the default.
    expect(linesOf(SAMPLE, config({ wordBreak: 'keep-all' }))).toEqual(linesOf(SAMPLE, config()));
  });

  it('never breaks between two letters of a word mixing hangul and hanja', () => {
    const md = '헌법(憲法)은 국가(國家)의 기본법(基本法)이다 大韓民國은 오래되었다';
    for (const chars of [6, 7, 8, 9]) {
      const lines = linesOf(md, config({}, chars));
      for (let i = 0; i + 1 < lines.length; i++) {
        const end = [...lines[i]!.trimEnd()].pop()!;
        const start = [...lines[i + 1]!][0]!;
        // A break inside a word falls next to a bracket, never between
        // two letters.
        if (!lines[i]!.endsWith(' ') && md.includes(`${lines[i]}${lines[i + 1]!.split(' ')[0]}`)) {
          expect(/\p{L}/u.test(end) && /\p{L}/u.test(start), `${chars}: ${lines.join(' | ')}`).toBe(false);
        }
      }
    }
  });

  it('never starts a line with a closing mark, a pause or a stop, even breaking between syllables', () => {
    const md = '그는 “안녕하세요”라고 말했다. 「국어」의 규칙은 간단하다! 정말일까? (그렇다) 하나, 둘, 셋.';
    for (const chars of [6, 7, 8, 9, 10, 11, 12]) {
      for (const cjk of [{}, { wordBreak: 'normal' as const }]) {
        const lines = linesOf(md, config(cjk, chars));
        for (const l of lines) expect(l, `${chars} ${JSON.stringify(cjk)}: ${lines.join(' | ')}`).not.toMatch(/^[”’)\]}」』.,!?、。]/);
        for (const l of lines) expect(l.trimEnd()).not.toMatch(/[“‘(「『]$/);
      }
    }
  });

  it('justifies in the word spaces, not between syllables', () => {
    const c = config({}, 20);
    c.bodyText = { ...c.bodyText, textAlign: 'justify' };
    const lines = paragraphLines(buildDocument({ markdown: `${SAMPLE} ${SAMPLE}` }, c));
    const full = lines.slice(0, -1);
    expect(full.length).toBeGreaterThan(2);
    // The spaces take the slack (Knuth–Plass), the syllables none.
    // A line the spaces cannot fill within maxWordSpacing is set ragged
    // (the stub's space is a quarter of a syllable).
    expect(full.some((l) => l.justifiedSpaceRatio !== undefined && l.justifiedSpaceRatio > 1)).toBe(true);
    for (const line of full) expect(line.justifiedSpaceRatio !== undefined || line.ragged === true, line.text).toBe(true);
    for (const line of full) {
      expect(line.letterSpacing).toBeUndefined();
      for (const s of line.segments ?? []) expect(s.tracking ?? 0).toBe(0);
      expect(line.cjkLoose).toBeUndefined();
    }
  });

  it('takes a little letter spacing only where the spaces alone would pass their limit (maxJustifyTracking)', () => {
    const c = config({}, 9);
    c.bodyText = { ...c.bodyText, textAlign: 'justify' };
    const loose = paragraphLines(buildDocument({ markdown: SAMPLE }, c));
    expect(loose.some((l) => l.ragged)).toBe(true);
    expect(loose.every((l) => l.letterSpacing === undefined)).toBe(true);
    c.bodyText = { ...c.bodyText, maxJustifyTracking: 100 };
    const tracked = paragraphLines(buildDocument({ markdown: SAMPLE }, c));
    expect(tracked.some((l) => (l.letterSpacing ?? 0) !== 0)).toBe(true);
    expect(tracked.filter((l) => l.ragged).length).toBeLessThan(loose.filter((l) => l.ragged).length);
  });

  it('follows a paragraph style that asks for breaks between syllables', () => {
    const md = `${SAMPLE}\n\n:::paragraphs{style="p"}\n${SAMPLE}\n:::\n`;
    const blocks = buildDocument({ markdown: md }, config({}, 8, { paragraphStyles: [{ id: 'p', wordBreak: 'normal' }] }))
      .blocks.filter((b) => b.type === 'paragraph').map((b) => b.lines.map((l) => l.text));
    expect(wordsWhole(SAMPLE, blocks[0]!)).toBe(true);
    expect(wordsWhole(SAMPLE, blocks[1]!)).toBe(false);
  });

  it('sets Korean quoted in an English paragraph word by word too', () => {
    const lines = linesOf(SAMPLE, config({}, 8, {}, 'en'));
    // Outside a Korean document the default is normal: breaks between
    // syllables, but still no closing mark at a line start.
    expect(lines.every((l) => !/^[.,]/.test(l))).toBe(true);
  });
});

describe('Korean cjk defaults (#2013)', () => {
  it('resolves keep-all, the basic line-break level and no compression', () => {
    const ko = resolveCjkConfig(undefined, 'ko-KR');
    expect(ko.wordBreak).toBe('keep-all');
    expect(ko.lineBreak).toBe('basic');
    expect(ko.punctuationWidth).toBe('fullwidth');
    expect(ko.compressAdjacent).toBe(false);
    expect(ko.trimLineStart).toBe(false);
    // Auto and normal written out.
    expect(resolveCjkConfig({ wordBreak: 'auto' }, 'ko').wordBreak).toBe('keep-all');
    expect(resolveCjkConfig({ wordBreak: 'normal' }, 'ko').wordBreak).toBeUndefined();
    // A region named wins over the Korean conventions.
    expect(resolveCjkConfig({ region: 'japan' }, 'ko').lineBreak).toBe('ja-very-strict');
    // Chinese and Japanese as before.
    expect(resolveCjkConfig(undefined, 'zh-Hans').wordBreak).toBeUndefined();
    expect(resolveCjkConfig(undefined, 'zh-Hans').lineBreak).toBe('gb');
    expect(resolveCjkConfig(undefined, 'ja').wordBreak).toBeUndefined();
  });

  it('keeps normal when written, as it differs from Auto in a Korean document', () => {
    expect(stripCjkDefaults({ wordBreak: 'normal' })).toEqual({ wordBreak: 'normal' });
    expect(stripCjkDefaults({ wordBreak: 'auto' })).toBeUndefined();
  });
});

describe('Korean built-in strings (#2013)', () => {
  it('is a document language', () => {
    expect(DOCUMENT_LANGUAGES.find((l) => l.tag === 'ko')?.name).toBe('한국어');
    expect(isCjkLanguage('ko-KR')).toBe(true);
    expect(stringsKeyOf('ko-KR')).toBe('ko');
  });

  it('names figures and tables, continuations, cross-references and the bibliography', () => {
    const [figure, table] = defaultResourceTypes('ko');
    expect([figure!.name, table!.name, figure!.numberingTemplate]).toEqual(['그림', '표', '{h1}-{n}']);
    expect(defaultTableContinuationStrings('ko-KR')).toEqual({ continuedSuffix: '(계속)', continuesMarker: '다음 쪽에 계속' });
    expect(defaultCrossRefStrings('ko')).toEqual({ chapter: '제{n}장', section: '{n}절', page: '{n}쪽' });
    expect(defaultBibliographyTitle('ko')).toBe('참고 문헌');
    expect(exerciseWords('ko').exercise).toBe('연습 문제');
  });

  it('heads a Korean index with initial consonants, before the Latin letters', () => {
    const entry = (path: string[], pageIndex: number): OutlineEntry => ({
      kind: 'indexMark', level: 0, title: path.join('!'), number: '', numbered: false, listed: false,
      indexMark: { index: '', path, sourceStart: pageIndex * 100 + path.length },
      pageIndex, pageLabel: String(pageIndex + 1), pageFormat: 'decimal',
    });
    const outline = ['해시', '가나다', '까치', 'API', '나무', '다리', '바다', '빵'].map((t, i) => entry([t], i));
    const blocks: ContentBlock[] = expandIndexDirectives(parseMarkdown(':::index'), outline, resolveAllConfig({ locale: 'ko' })).blocks;
    const rows = blocks.filter((b) => b.index).map((b) => `${b.index!.group ? `[${b.index!.group}] ` : ''}${b.text.split(/[ ,]/)[0]}`);
    expect(rows).toEqual(['[ㄱ] 가나다', '까치', '[ㄴ] 나무', '[ㄷ] 다리', '[ㅂ] 바다', '빵', '[ㅎ] 해시', '[A] API']);
  });
});
