import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { VDTDesignTextBlock, VDTDocument } from '../../vdt.js';
import type { PostextConfig } from '../../types.js';

// A match's columns divide a word wider than the cell as the text does: at
// a syllable, with its hyphen, in the document's language (#2208); and each
// row is as tall as the lines its cells are set in.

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

const mm = (value: number) => ({ value, unit: 'mm' as const });
const pt = (value: number) => ({ value, unit: 'pt' as const });
const MD = `:::callout{type="panel"}

:::exercise{type="match"}
Relaciona cada grupo con su característica.
- Mitos norteamericanos y asiáticos -> Intervienen unos padres primordiales
- Mitos africanos -> La tierra suele existir antes
:::

:::
`;
const build = (enabled: boolean, editing = false): VDTDocument => buildDocument({ markdown: MD, ...(editing ? { editing: true } : {}) }, {
  locale: 'es',
  headings: { balancing: { enabled: false } },
  bodyText: { hyphenation: { enabled, locale: 'es' } },
  // A narrow two-column page: a cell holds about ten letters.
  page: { width: mm(110), height: mm(210), margins: { top: mm(10), bottom: mm(10), left: mm(10), right: mm(10) } },
  layout: { layoutType: 'double' },
  calloutStyles: [{ id: 'panel', padding: { top: pt(15), right: pt(15), bottom: pt(8), left: pt(15) } }],
} as PostextConfig, createMeasurementCache());

const cells = (doc: VDTDocument): VDTDesignTextBlock[] =>
  doc.blocks.flatMap((b) => (/-match-\d+$/.test(b.callout?.styleId ?? '') ? b.designOverlay?.blocks ?? [] : []))
    .filter((d): d is VDTDesignTextBlock => d.kind === 'text' && d.lines.length > 0);

describe('match cells (#2208)', () => {
  for (const enabled of [true, false]) {
    it(`divides a word too wide for its cell at a syllable, with a hyphen (hyphenation ${enabled ? 'on' : 'off'})`, () => {
      const doc = build(enabled);
      const texts = cells(doc).map((c) => c.lines.map((l) => l.text));
      const left = texts.find((t) => t.join(' ').startsWith('Mitos norte') || t.join('').startsWith('Mitosnorte'))!;
      expect(left).toBeDefined();
      // norteamericanos is wider than the cell: cut after a syllable, with
      // the hyphen; joined again it is the word.
      const at = left.findIndex((l) => l.startsWith('norte'));
      expect(at).toBeGreaterThanOrEqual(0);
      expect(left[at]!.endsWith('-')).toBe(true);
      expect(left[at]!.slice(0, -1) + left[at + 1]).toMatch(/^norteameri/);
      // Never cut at a character.
      expect((doc.contentWarnings ?? []).filter((w) => w.kind === 'wordDividedByCharacter')).toEqual([]);
      expect((doc.contentWarnings ?? []).some((w) => w.kind === 'wordDividedBySyllable')).toBe(true);
    });
  }

  it('makes each row as tall as the lines its cells are set in', () => {
    const doc = build(true);
    const all = cells(doc);
    expect(all.length).toBe(4);
    for (const c of all) {
      // The last line's baseline stays inside the cell's own row.
      const last = c.lines[c.lines.length - 1]!;
      expect(last.baselineY).toBeLessThanOrEqual(c.bbox.y + c.bbox.height);
    }
    // The rows follow one another: the second starts below the first's lines.
    const rows = [...new Set(all.map((c) => c.bbox.y))].sort((a, b) => a - b);
    expect(rows.length).toBe(2);
    const firstRowEnd = Math.max(...all.filter((c) => c.bbox.y === rows[0]).map((c) => c.lines[c.lines.length - 1]!.baselineY));
    expect(firstRowEnd).toBeLessThan(rows[1]!);
  });

  it('keeps the division in the editing layout', () => {
    const doc = build(true, true);
    expect(cells(doc).some((c) => c.lines.some((l) => l.text.endsWith('-')))).toBe(true);
  });
});
