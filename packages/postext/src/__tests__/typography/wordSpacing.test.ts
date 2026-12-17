import { describe, expect, it } from 'vitest';
import { buildDocument, renderPageToCanvas, renderToHtml, stripConfigDefaults, collectConfigWarnings } from '../../index.js';
import { resolveAllConfig } from '../../pipeline/config.js';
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
const em = (value: number) => ({ value, unit: 'em' as const });

function spaceWidthsOf(doc: ReturnType<typeof buildDocument>): number[] {
  const out: number[] = [];
  for (const b of doc.blocks) {
    for (const l of b.lines) {
      for (const s of l.segments ?? []) {
        if (s.kind === 'space') out.push(s.width);
      }
    }
  }
  return out;
}

describe('wordSpacing (#2290)', () => {
  it('widens and tightens word spaces on bodyText ragged lines', () => {
    const md = 'One two three four.\n';
    const base = buildDocument({ markdown: md }, { bodyText: { textAlign: 'left', fontSize: pt(12) } }, createMeasurementCache());
    const wide = buildDocument({ markdown: md }, { bodyText: { textAlign: 'left', fontSize: pt(12), wordSpacing: em(0.5) } }, createMeasurementCache());
    const tight = buildDocument({ markdown: md }, { bodyText: { textAlign: 'left', fontSize: pt(12), wordSpacing: em(-0.1) } }, createMeasurementCache());

    const baseLine = base.blocks[0]!.lines[0]!;
    const wideLine = wide.blocks[0]!.lines[0]!;
    const tightLine = tight.blocks[0]!.lines[0]!;

    expect(wide.blocks[0]!.wordSpacing).toBeGreaterThan(0);
    expect(tight.blocks[0]!.wordSpacing).toBeLessThan(0);
    expect(wideLine.bbox.width).toBeGreaterThan(baseLine.bbox.width);
    expect(tightLine.bbox.width).toBeLessThan(baseLine.bbox.width);

    const wideSpaces = spaceWidthsOf(wide);
    const tightSpaces = spaceWidthsOf(tight);
    expect(wideSpaces.length).toBe(3);
    expect(tightSpaces.length).toBe(3);
    expect(wideSpaces[0]!).toBeGreaterThan(tightSpaces[0]!);
  });

  it('supports paragraphStyles wordSpacing, minWordSpacing, and maxWordSpacing', () => {
    const md = ':::paragraphs{style="loose"}\nAlpha beta gamma delta.\n:::\n';
    const cfg = {
      bodyText: { textAlign: 'left' as const, fontSize: pt(12) },
      paragraphStyles: [{
        id: 'loose',
        wordSpacing: pt(6),
        minWordSpacing: 0.7,
        maxWordSpacing: 1.8,
      }],
    };
    expect(collectConfigWarnings(cfg)).toEqual([]);
    const doc = buildDocument({ markdown: md }, cfg, createMeasurementCache());
    expect(doc.blocks[0]!.wordSpacing).toBeGreaterThan(0);
    const spaces = spaceWidthsOf(doc);
    expect(spaces.length).toBe(3);
    expect(spaces[0]!).toBeGreaterThan(6);
  });

  it('supports frame.look.body.wordSpacing on composed pages', () => {
    const cfg = {
      page: { width: pt(300), height: pt(200) },
      calloutStyles: [{ id: 'box', body: { fontSize: pt(12), textAlign: 'left' as const } }],
      pageTemplates: [{
        id: 't',
        header: false as const,
        footer: false as const,
        frames: [
          { name: 'a', style: 'box', width: pt(200), height: pt(40), placement: { anchor: { to: 'page' as const, edge: 'top-left' as const }, offset: { x: pt(20), y: pt(20) } } },
          { name: 'b', style: 'box', width: pt(200), height: pt(40), look: { body: { wordSpacing: em(0.5), minWordSpacing: 0.8, maxWordSpacing: 1.5 } }, placement: { anchor: { to: 'page' as const, edge: 'top-left' as const }, offset: { x: pt(20), y: pt(80) } } },
        ],
      }],
    };
    expect(collectConfigWarnings(cfg)).toEqual([]);
    const md = '::::page{template="t"}\n:::frame{slot="a"}\nOne two three.\n:::\n:::frame{slot="b"}\nOne two three.\n:::\n::::\n';
    const doc = buildDocument({ markdown: md }, cfg, createMeasurementCache());
    const [fa, fb] = doc.pages[0]!.composed!.frames;
    const ba = (doc.pages[0]!.floats ?? []).find((b) => fa!.blockIds.includes(b.id) && b.lines.length > 0)!;
    const bb = (doc.pages[0]!.floats ?? []).find((b) => fb!.blockIds.includes(b.id) && b.lines.length > 0)!;
    expect(ba.wordSpacing).toBeUndefined();
    expect(bb.wordSpacing).toBeGreaterThan(0);
    expect(bb.lines[0]!.bbox.width).toBeGreaterThan(ba.lines[0]!.bbox.width);
  });

  it('supports characterStyles wordSpacing on inline spans', () => {
    const cfg = {
      bodyText: { textAlign: 'left' as const, fontSize: pt(12) },
      characterStyles: [{ id: 'wide-words', wordSpacing: pt(8) }],
    };
    const plain = buildDocument({ markdown: 'a b c d\n' }, cfg, createMeasurementCache());
    const styled = buildDocument({ markdown: 'a :span[b c]{style="wide-words"} d\n' }, cfg, createMeasurementCache());
    expect(styled.blocks[0]!.lines[0]!.bbox.width).toBeGreaterThan(plain.blocks[0]!.lines[0]!.bbox.width + 5);
  });

  it('round-trips wordSpacing through resolveConfig and stripDefaults', () => {
    const input = {
      bodyText: { wordSpacing: em(0.15) },
      paragraphStyles: [{ id: 'p', wordSpacing: pt(2), minWordSpacing: 0.75, maxWordSpacing: 1.6 }],
      characterStyles: [{ id: 'c', wordSpacing: em(0.2) }],
      calloutStyles: [{ id: 'box', body: { wordSpacing: pt(3), minWordSpacing: 0.7, maxWordSpacing: 1.9 }, titleStyle: { wordSpacing: em(0.1) } }],
    };
    const resolved = resolveAllConfig(input);
    expect(resolved.bodyText.wordSpacing).toEqual(em(0.15));
    const stripped = stripConfigDefaults(input);
    expect(stripped.bodyText?.wordSpacing).toEqual(em(0.15));
    expect(stripped.paragraphStyles?.[0]?.wordSpacing).toEqual(pt(2));
    expect(stripped.characterStyles?.[0]?.wordSpacing).toEqual(em(0.2));
  });
});

function captureCanvasFillText(doc: ReturnType<typeof buildDocument>, pageIndex = 0): { text: string; x: number; y: number; letterSpacing: string }[] {
  const calls: { text: string; x: number; y: number; letterSpacing: string }[] = [];
  const state: Record<string | symbol, unknown> = { letterSpacing: '0px', font: '', fillStyle: '' };
  const ctx: Record<string | symbol, unknown> = new Proxy(state, {
    get(target: Record<string | symbol, unknown>, key) {
      if (key === 'fillText') {
        return (text: string, x: number, y: number) => {
          calls.push({ text, x, y, letterSpacing: String(target.letterSpacing ?? '0px') });
        };
      }
      if (key === 'measureText') return (str: string) => new StubCtx().measureText(str);
      if (key in target) return target[key];
      return () => undefined;
    },
    set(target, key, value) { target[key] = value; return true; },
  });
  renderPageToCanvas(doc.pages[pageIndex]!, doc, { width: 0, height: 0, getContext: () => ctx } as unknown as HTMLCanvasElement);
  return calls;
}

describe('space-only character style spacing on Canvas (#2390)', () => {
  for (const kind of ['letterSpacing', 'wordSpacing'] as const) {
    it(`shifts the following words on Canvas for space-only ${kind} (single-line fast path)`, () => {
      const paint = (gapPt: number) => {
        const doc = buildDocument(
          { markdown: 'T:span[ ]{style="gap"}TILT LI TILT', resources: [] },
          {
            page: { dpi: 144 },
            bodyText: { fontFamily: 'Arial', fontSize: pt(20), textAlign: 'left' },
            characterStyles: [{ id: 'gap', [kind]: pt(gapPt) }],
          },
          createMeasurementCache(),
        );
        const line = doc.pages[0]!.columns[0]!.blocks[0]!.lines[0]!;
        const calls = captureCanvasFillText(doc);
        return { doc, line, calls };
      };

      const base = paint(0);
      expect(base.line.segments![1]!.charStyle?.style).toBe('gap');
      expect(base.calls.some((c) => c.text === 'T TILT LI TILT')).toBe(false);
      const baseOrigin = base.calls.find((c) => c.text === 'T')!.x;
      const baseNextX = base.calls.find((c) => c.text === 'TILT')!.x;
      const baseLiX = base.calls.find((c) => c.text === 'LI')!.x;

      // At 144 dpi, 1 pt = 2 px.
      for (const gapPt of [2, 6, 8, 12, -2]) {
        const res = paint(gapPt);
        const deltaPx = gapPt * 2;
        expect(res.line.segments![1]!.width).toBeCloseTo(base.line.segments![1]!.width + deltaPx, 5);
        expect(res.line.segments![1]!.charStyle?.style).toBe('gap');
        expect(res.calls.some((c) => c.text === 'T TILT LI TILT')).toBe(false);
        expect(res.calls.find((c) => c.text === 'T')!.x).toBeCloseTo(baseOrigin, 5);
        expect(res.calls.find((c) => c.text === 'TILT')!.x).toBeCloseTo(baseNextX + deltaPx, 5);
        expect(res.calls.find((c) => c.text === 'LI')!.x).toBeCloseTo(baseLiX + deltaPx, 5);
        // Adjacent unstyled words must keep zero letter-spacing on Canvas.
        for (const call of res.calls) expect(call.letterSpacing).toBe('0px');
      }

      // HTML backend also shifts the word after the styled space by the same delta.
      const wideHtml = renderToHtml(paint(8).doc);
      const baseHtml = renderToHtml(base.doc);
      const leftOf = (html: string, word: string): number => {
        const m = new RegExp(`left:([\\d.]+)px[^>]*>${word}<`).exec(html);
        expect(m).not.toBeNull();
        return Number(m![1]);
      };
      expect(leftOf(wideHtml, 'TILT') - leftOf(baseHtml, 'TILT')).toBeCloseTo(16, 2);
    });

    it(`shifts the following word on Canvas when the styled space is the only space on the line (${kind})`, () => {
      const paint = (gapPt: number) => {
        const doc = buildDocument(
          { markdown: 'T:span[ ]{style="gap"}TILT', resources: [] },
          {
            page: { dpi: 144 },
            bodyText: { fontFamily: 'Arial', fontSize: pt(20), textAlign: 'justify' },
            characterStyles: [{ id: 'gap', [kind]: pt(gapPt) }],
          },
          createMeasurementCache(),
        );
        return captureCanvasFillText(doc);
      };

      const base = paint(0);
      const wide = paint(8);
      expect(wide.find((c) => c.text === 'T')!.x).toBeCloseTo(base.find((c) => c.text === 'T')!.x, 5);
      expect(wide.find((c) => c.text === 'TILT')!.x).toBeCloseTo(base.find((c) => c.text === 'TILT')!.x + 16, 5);
    });

    it(`shifts the following word on Canvas for space-only ${kind} in a multi-line Knuth-Plass paragraph`, () => {
      const md = 'T:span[ ]{style="gap"}TILT alpha beta gamma delta epsilon zeta eta theta iota kappa lambda.';
      const paint = (gapPt: number) => {
        const doc = buildDocument(
          { markdown: md, resources: [] },
          {
            page: { width: pt(200), height: pt(300), dpi: 144, margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
            bodyText: { fontFamily: 'Arial', fontSize: pt(12), textAlign: 'left', hyphenation: { enabled: false } },
            characterStyles: [{ id: 'gap', [kind]: pt(gapPt) }],
          },
          createMeasurementCache(),
        );
        const block = doc.pages[0]!.columns[0]!.blocks[0]!;
        expect(block.lines.length).toBeGreaterThan(1);
        return { line: block.lines[0]!, calls: captureCanvasFillText(doc) };
      };

      const base = paint(0);
      const wide = paint(8);
      const tight = paint(-2);
      expect(wide.line.segments![1]!.charStyle?.style).toBe('gap');
      expect(wide.calls.find((c) => c.text === 'T')!.x).toBeCloseTo(base.calls.find((c) => c.text === 'T')!.x, 5);
      expect(wide.calls.find((c) => c.text === 'TILT')!.x).toBeCloseTo(base.calls.find((c) => c.text === 'TILT')!.x + 16, 5);
      expect(tight.calls.find((c) => c.text === 'TILT')!.x).toBeCloseTo(base.calls.find((c) => c.text === 'TILT')!.x - 4, 5);
    });

    it(`shifts the following word on Canvas in a composed page frame for space-only ${kind}`, () => {
      const paint = (gapPt: number) => {
        const cfg = {
          page: { width: pt(300), height: pt(200), dpi: 144 },
          calloutStyles: [{ id: 'box', body: { fontFamily: 'Arial', fontSize: pt(20), textAlign: 'left' as const } }],
          characterStyles: [{ id: 'gap', [kind]: pt(gapPt) }],
          pageTemplates: [{
            id: 't',
            header: false as const,
            footer: false as const,
            frames: [{
              name: 'a',
              style: 'box',
              width: pt(240),
              height: pt(60),
              placement: { anchor: { to: 'page' as const, edge: 'top-left' as const }, offset: { x: pt(20), y: pt(20) } },
            }],
          }],
        };
        const md = '::::page{template="t"}\n:::frame{slot="a"}\nT:span[ ]{style="gap"}TILT LI TILT\n:::\n::::\n';
        const doc = buildDocument({ markdown: md, resources: [] }, cfg, createMeasurementCache());
        return captureCanvasFillText(doc);
      };

      const base = paint(0);
      const baseOrigin = base.find((c) => c.text === 'T')!.x;
      const baseNextX = base.find((c) => c.text === 'TILT')!.x;
      for (const gapPt of [2, 6, 8, 12, -2]) {
        const calls = paint(gapPt);
        expect(calls.find((c) => c.text === 'T')!.x).toBeCloseTo(baseOrigin, 5);
        expect(calls.find((c) => c.text === 'TILT')!.x).toBeCloseTo(baseNextX + gapPt * 2, 5);
      }
    });
  }
});
