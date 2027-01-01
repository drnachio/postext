// Public entry with the installed engine. TestCells gives a regular space
// 0.25 em, an NBSP 0.5 em and a CJK character one em.
import { readFileSync } from 'node:fs';
import { afterAll, beforeAll, expect, it } from 'vitest';
import {
  type InlineSpan, cachedMeasureBlock, cachedMeasureRichBlock, createMeasurementCache, initLineBreaker,
  measureBlock, measureRichBlock, setHyphenationLocale, withMeasureLanguage,
} from '../dist/index.js';
import { forgetMeasuredFaces, measureWithFontFiles, noteMeasuredFace } from '../dist/shaping/index.js';

const fonts = ['400 16px "Test"', '700 16px "Test"', 'italic 400 16px "Test"', 'italic 700 16px "Test"'] as const;
const options = { textAlign: 'left', optimal: true } as const;
const span = (text: string, fields: Partial<InlineSpan> = {}): InlineSpan => ({ text, bold: false, italic: false, ...fields });

beforeAll(async () => {
  await initLineBreaker();
  await measureWithFontFiles({ onUnmeasuredFont: f => { throw Error(f); } });
  const bytes = readFileSync(new URL('../src/__tests__/fixtures/measurement/TestCells.ttf', import.meta.url));
  for (const weight of [400, 700]) for (const style of ['normal', 'italic']) {
    expect(noteMeasuredFace('Test', weight, style, bytes)).toBe(true);
  }
  const garamond = readFileSync(new URL('../../postext-cli/fonts/EBGaramond-400.ttf', import.meta.url));
  expect(noteMeasuredFace('Garamond', 400, 'normal', garamond)).toBe(true);
  setHyphenationLocale('en-US');
});

afterAll(() => forgetMeasuredFaces(['Test', 'Garamond']));

function measured(cache: ReturnType<typeof createMeasurementCache>, spans: InlineSpan[], max = 300) {
  const direct = measureRichBlock(spans, ...fonts, max, 22, options);
  for (let i = 0; i < 2; i++) expect(cachedMeasureRichBlock(spans, ...fonts, max, 22, options, cache)).toEqual(direct);
  return direct.lines.flatMap(l => l.segments ?? []);
}

it('retains the current destination, the exact supplied space and a scaled note on a cache hit', () => {
  const cache = createMeasurementCache();
  for (const ref of [
    { resourceId: 'f1', pageIndex: 0 }, { resourceId: 'f1', pageIndex: 7 },
    { resourceId: 'f1@a3' }, { resourceId: 'f1', anchor: true as const, pageIndex: 3 },
  ]) {
    const parts = measured(cache, [span('See '), span('Fig. 1', { ref }), span(' here.')]);
    expect(parts[2]).toMatchObject({ text: 'Fig. 1', width: 44, refResourceId: ref.resourceId });
    expect(parts[2]?.refPageIndex).toBe('pageIndex' in ref ? ref.pageIndex : undefined);
    expect(parts[2]?.refAnchor).toBe('anchor' in ref ? true : undefined);
  }
  const parts = measured(cache, [
    span('Fig.\u00a01', { ref: { resourceId: 't' } }), span('1', { footnote: { id: 'a', scale: 0.7 } }),
    span(' see'), span('2', { footnote: { id: 'b', place: 'side' } }),
  ]);
  expect(parts[0]?.width).toBe(48);
  expect(parts[1]).toMatchObject({ footnoteId: 'a', fontString: '400 11.2px "Test"' });
  expect(parts.at(-1)).toMatchObject({ footnoteId: 'b', width: 0, sideMarker: { runs: [{ dx: -8 }] } });
});

function formula(label: string, widthPx = 14.25): InlineSpan {
  return span('\ufffc', {
    math: { tex: 'a', sourceStart: 0, sourceEnd: 3 },
    mathRender: {
      tex: 'a', svg: `<svg aria-label="${label}"/>`, paths: [{ d: 'M0 0L1 0', fill: label === 'A' ? '#000000' : '#eeeeee' }],
      displayMode: false, viewBox: { minX: 0, minY: 0, width: 12, height: 12 },
      widthPx, heightPx: 12, ascentPx: 10, depthPx: 2, scale: 1,
    },
  });
}

it('keeps new drawings on identical geometry in logical order across lines, without changing earlier results', () => {
  const cache = createMeasurementCache();
  const read = (a: string, b: string) => measured(cache, [span('A '), formula(a), span(' and '), formula(b)], 55);
  const pictures = (parts: ReturnType<typeof read>) => parts.filter(s => s.mathRender).map(s => s.mathRender?.svg);
  const earlier = read('A', 'B');
  expect(pictures(earlier)).toEqual(['<svg aria-label="A"/>', '<svg aria-label="B"/>']);
  expect(pictures(read('B', 'A'))).toEqual(['<svg aria-label="B"/>', '<svg aria-label="A"/>']);
  expect(pictures(earlier)).toEqual(['<svg aria-label="A"/>', '<svg aria-label="B"/>']);
  expect(measured(cache, [formula('A', 22)])[0]?.width).toBe(22);
});

it('shapes parsed words in a chip literally and uses the supplied swatch and annotation sizes', () => {
  const cache = createMeasurementCache();
  const [chip, swatch] = measured(cache, [
    span('\ue1a0', { chip: { spans: [span('*a*'), span('b', { bold: true })] } }),
    span('\u2064', { swatch: { color: '#ff0000', box: { sidePx: 7, gapPx: 3 } } }),
  ]);
  expect(chip).toMatchObject({ kind: 'chip', width: 32, chip: { runs: [
    { text: '*a*', fontString: fonts[0] }, { text: 'b', bold: true, fontString: fonts[1] },
  ] } });
  expect(swatch).toMatchObject({ kind: 'swatch', width: 10, swatch: { color: '#ff0000', side: 7 } });
  const caps = measured(cache, [span('\ue1a0', { smallCaps: true, chip: { spans: [span('key')] } })]);
  expect(caps[0]?.chip?.runs[0]?.text).toBe('KEY');
  expect(caps[0]?.width).toBeCloseTo(16.8, 8);
  const fontString = '400 6px "Test"';
  const note = measured(cache, [
    span('寶玉'), span('甲戌側批', { warichu: { id: 1, open: '〔', close: '〕', fontString } }), span('道。'),
  ]);
  expect(note.map(s => s.text).join('')).toBe('寶玉〔甲戌側批〕道。');
  expect(note[2]).toMatchObject({ width: 12, warichu: { upper: '甲戌', lower: '側批', fontString } });
  const ruby = measured(cache, [span('見'), span('紅', { ruby: { id: 1, text: 'ren', fontString } }), span('樓。')]);
  expect(ruby[1]?.ruby).toMatchObject({ text: 'ren', rtWidth: 9, runs: [{ fontString }] });
});

it('accepts 1.149.1 break coordinates on the original measure and a slightly wider one', () => {
  const cache = createMeasurementCache();
  withMeasureLanguage('en-US', () => {
    for (const [text, width, path, at, lines, hyphenate, textAlign] of [
      ['alpha beta gamma delta', 100, 'plain', [3, 8], ['alpha beta', 'gamma delta'], false, 'left'],
      ['Long-term planning and choices', 98, 'rich', [3, 7, 10], ['Long-term', 'planning and', 'choices'], false, 'left'],
      ['Long-term planning and choices', 98, 'plain', [2, 6, 9], ['Long-term', 'planning and', 'choices'], false, 'justify'],
      ['Every\u00adthing is relative', 68, 'rich', [1, 5, 8], ['Every-', 'thing is', 'relative'], false, 'left'],
      ['Different opportunities today', 98, 'rich', [5, 13, 20], ['Different', 'opportuni-', 'ties today'], true, 'left'],
      ['The last thing to see.', 92, 'plain', [3, 7, 10], ['The last', 'thing to', 'see.'], true, 'left'],
    ] as const) {
      const settings = { optimal: true, optimalRagged: true, hyphenate, textAlign };
      const direct = measureBlock(text, fonts[0], width, 22, settings);
      const keepBreaks = { path, at: [...at] };
      expect(direct.breaks).toEqual(keepBreaks);
      expect(direct.lines.map(l => l.text)).toEqual(lines);
      for (const w of [width, width + 3]) {
        const kept = cachedMeasureBlock(text, fonts[0], w, 22, { ...settings, keepBreaks }, cache);
        expect(kept.lines.map(l => l.text)).toEqual(lines);
      }
    }
  });
});

it('retains the right cell boundaries through composition and cache reuse', () => {
  const cache = createMeasurementCache();
  const href = '#entry';
  const ranges = [{ start: 1, end: 3, href }, { start: 3, end: 5, href }];
  const link = span('甲乙丙丁戊己', { links: ranges });
  expect(measured(cache, [link]).map(s => s.text)).toEqual(['甲', '乙丙', '丁戊', '己']);
  expect(measured(cache, [span(link.text)]).map(s => s.text)).toEqual([link.text]);
  const parts = measured(cache, [span('甲乙\u200b丙丁Pneumonoultramicroscopic甲乙')], 83);
  expect(parts.map(s => s.text).join('').replaceAll('-', '')).toEqual('甲乙丙丁Pneumonoultramicroscopic甲乙');
  const number = measureBlock('甲¥5,999。乙', fonts[0], 30, 22, options);
  expect(number.lines[1]).toMatchObject({ text: '¥5,999', wordOverflow: true, numberOverflow: true, hyphenated: false });
});

it('measures the visible word across silent soft hyphens and retains a real interior cut', () => {
  const face = '400 16px "Garamond"';
  for (const plain of [false, true]) {
    for (const letterSpacingPx of [-0.5, 0, 1]) {
      const setting = { textAlign: 'left', hyphenate: true, letterSpacingPx } as const;
      const lines = (text: string, width = 300) => (plain
        ? measureBlock(text, face, width, 20, setting)
        : measureRichBlock([span(text)], face, face, face, face, width, 20, setting)).lines;
      for (const raw of ['\u00adAlice', 'Alice\u00ad', '“\u00adAlice”', '(Alice\u00ad)']) {
        const [visible] = lines(raw.replace('\u00ad', ''));
        const result = lines(raw);
        expect(result).toHaveLength(1);
        expect(result[0]!.text).toEqual(visible!.text);
        expect(result[0]!.bbox.width).toBeCloseTo(visible!.bbox.width, 7);
        expect(result[0]!.hyphenated).toBe(false);
      }
      expect(lines('Al\u00adice', 26).map(l => l.text)).toEqual(['Al-', 'ice']);
    }
  }
});

it('flags only a protected number wider than its own line, including in the cache', () => {
  const cache = createMeasurementCache();
  for (const width of [30, 48, 96]) {
    for (const text of ['甲¥5,999。乙', '甲\u200b¥5,999\u200b乙']) {
      const spans = [span(text)];
      const plain = measureBlock(text, fonts[0], width, 22, options);
      const styled = measureRichBlock(spans, ...fonts, width, 22, options);
      expect(cachedMeasureBlock(text, fonts[0], width, 22, options, cache)).toEqual(plain);
      expect(cachedMeasureRichBlock(spans, ...fonts, width, 22, options, cache)).toEqual(styled);
      for (const result of [plain, styled]) {
        expect(result.lines.map(l => l.text).join('')).toEqual(text.replaceAll('\u200b', ''));
        const amount = result.lines.find(l => l.text.includes('¥5,999'));
        expect(amount).toBeDefined();
        for (const l of result.lines) {
          const over = l === amount && width < 48;
          expect(!!l.wordOverflow).toBe(over);
          expect(!!l.numberOverflow).toBe(over);
        }
      }
    }
  }
});
