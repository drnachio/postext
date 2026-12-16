import { describe, expect, it } from 'vitest';
import { buildDocument, stripConfigDefaults, collectConfigWarnings } from '../../index.js';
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
