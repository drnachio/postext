import { describe, expect, it } from 'vitest';
import { DOMParser } from '@xmldom/xmldom';
import {
  buildDocument,
  renderToHtml,
  formatGivenBreaks,
  stampGivenBreakHashes,
} from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });

describe('paragraphs with given line breaks (#2285)', () => {
  it('keeps a repeated Portuguese hyphen visible but out of the copied text (#2745)', () => {
    const hidden = '<span aria-hidden="true" style="-webkit-user-select:none;user-select:none;">-</span>';
    for (const word of ['-ia', '**-ia**', '[-ia](https://example.org/)']) {
      const doc = buildDocument({ markdown: word + ' sempre.' }, { locale: 'pt' }, createMeasurementCache());
      const line = doc.pages[0]!.columns[0]!.blocks[0]!.lines[0]!;
      expect(line.text.startsWith('-ia')).toBe(true);
      expect(renderToHtml(doc)).not.toContain(hidden);
      line.repeatedHyphen = true;
      const html = renderToHtml(doc);
      expect(html).toContain(hidden + 'ia');
      const page = new DOMParser().parseFromString(html, 'text/html');
      for (const span of Array.from(page.getElementsByTagName('span'))) {
        if (span.getAttribute('aria-hidden') === 'true' && span.textContent === '-') span.parentNode!.removeChild(span);
      }
      expect(page.documentElement!.textContent).toContain('ia sempre.');
      expect(page.documentElement!.textContent).not.toContain('-ia');
    }
  });

  it('breaks at given offsets with a forced discretionary hyphen and no hardBreak flag', () => {
    const prose = 'Students should construir conclusiones from the evidence they gather in class.';
    // Break inside "conclusiones" right after "con" (offset = indexOf("conclusiones") + 3)
    const hyOffset = prose.indexOf('conclusiones') + 3;
    const secondOffset = prose.indexOf(' they');
    const spec = formatGivenBreaks(stampGivenBreakHashes(prose, [
      { offset: hyOffset, hyphen: true },
      { offset: secondOffset },
    ]));
    const md = `${prose} {breaks="${spec}"}\n`;
    const doc = buildDocument(
      { markdown: md },
      { page: { width: pt(300), height: pt(400) }, bodyText: { textAlign: 'left', fontSize: pt(11) } },
      createMeasurementCache(),
    );
    const lines = doc.blocks[0]!.lines;
    expect(lines.length).toBeGreaterThanOrEqual(3);
    expect(lines[0]!.text).toBe('Students should construir con-');
    expect(lines[0]!.hyphenated).toBe(true);
    expect(lines[0]!.hardHyphen).toBeUndefined();
    expect(lines[0]!.hardBreak).toBeUndefined();
    expect(lines[1]!.text).toBe('clusiones from the evidence');
    expect(lines[1]!.hardBreak).toBeUndefined();
    expect(lines[2]!.text).toContain('they gather in class.');

    // HTML wraps the break-added hyphen in a non-selectable span so search/copy keeps "conclusiones" whole.
    const html = renderToHtml(doc);
    expect(html).toContain('<span aria-hidden="true" style="-webkit-user-select:none;user-select:none;">-</span>');
    expect(html).not.toContain('{breaks=');
  });

  it('justifies forced non-last lines and borrows tracking within maxJustifyTracking while keeping last line ragged', () => {
    const prose = 'Alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron.';
    const b1 = prose.indexOf(' epsilon');
    const b2 = prose.indexOf(' iota');
    const spec = formatGivenBreaks(stampGivenBreakHashes(prose, [{ offset: b1 }, { offset: b2 }]));
    const md = `${prose} {breaks="${spec}"}\n`;
    const doc = buildDocument(
      { markdown: md },
      {
        // 22 chars × 7px = 154px; 138pt content width = 184px (30px slack across 3 spaces -> >1.5x, borrows tracking, stays <3x).
        page: { width: pt(198), height: pt(400), margins: { left: pt(30), right: pt(30), top: pt(30), bottom: pt(30) } },
        bodyText: { textAlign: 'justify', fontSize: pt(11), maxJustifyTracking: 30, maxWordSpacing: 1.5 },
      },
      createMeasurementCache(),
    );
    const lines = doc.blocks[0]!.lines;
    expect(lines.length).toBeGreaterThanOrEqual(3);
    expect(lines[0]!.text).toBe('Alpha beta gamma delta');
    expect(lines[0]!.isLastLine).toBe(false);
    expect(lines[0]!.justifiedSpaceRatio).toBeDefined();
    expect(lines[0]!.letterSpacing).toBeGreaterThan(0);
    expect(lines[lines.length - 1]!.isLastLine).toBe(true);
  });

  it('re-breaks from the first edited line while keeping earlier pinned lines intact', () => {
    const original = 'First line stays pinned here. Second line will be edited now. Third line finishes cleanly.';
    const b1 = original.indexOf(' Second');
    const b2 = original.indexOf(' Third');
    const spec = formatGivenBreaks(stampGivenBreakHashes(original, [{ offset: b1 }, { offset: b2 }]));

    // Edit line 2 (index 1) — line 0 hash still matches, line 1 hash mismatches!
    const edited = original.replace('Second line will be edited now.', 'Second line was rewritten with extra words so it wraps.');
    const md = `${edited} {breaks="${spec}"}\n`;
    const doc = buildDocument(
      { markdown: md },
      { page: { width: pt(240), height: pt(400), margins: { left: pt(20), right: pt(20), top: pt(20), bottom: pt(20) } }, bodyText: { textAlign: 'left', fontSize: pt(11) } },
      createMeasurementCache(),
    );
    const lines = doc.blocks[0]!.lines;
    // Line 0 stays bit-for-bit pinned!
    expect(lines[0]!.text).toBe('First line stays pinned here.');
    // Remainder re-breaks cleanly and contains all edited words.
    const rest = lines.slice(1).map((l) => l.text).join(' ');
    expect(rest).toContain('Second line was rewritten with extra words');
    expect(rest).toContain('Third line finishes cleanly.');

    // Edit line 0 — entire paragraph re-breaks normally from line 0.
    const editedFirst = original.replace('First', 'Modified');
    const docFirst = buildDocument(
      { markdown: `${editedFirst} {breaks="${spec}"}\n` },
      { page: { width: pt(180), height: pt(400), margins: { left: pt(20), right: pt(20), top: pt(20), bottom: pt(20) } }, bodyText: { textAlign: 'left', fontSize: pt(11) } },
      createMeasurementCache(),
    );
    expect(docFirst.blocks[0]!.lines[0]!.text).not.toBe('Modified line stays pinned here.');
    expect(docFirst.blocks.flatMap((b) => b.lines).map((l) => l.text).join(' ')).toContain('Third line finishes cleanly.');
  });
});
