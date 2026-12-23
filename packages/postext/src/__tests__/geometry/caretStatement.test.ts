// An isolated statement mark has no editable source, including when
// the last authored scalar occupies two UTF-16 code units (#2657).
import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { caretAt, caretRect, rangeRects } from '../../geometry/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { PostextConfig } from '../../index.js';

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext() {
    return { font: '', measureText: (s: string) => ({ width: s.length * 7 }) };
  }
};
const pt = (value: number) => ({ value, unit: 'pt' as const });

function compose(body: string, width: number, title = false) {
  const markdown = '---\ntitle: Test\n---\n\n:::callout{type="card"}\n' + body + '\n:::\n\nAfter.';
  const config: PostextConfig = {
    page: { dpi: 72, width: pt(width), height: pt(480),
      margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
    layout: { layoutType: 'single' },
    bodyText: { textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
    header: { elements: [] }, footer: { elements: [] },
    calloutStyles: [{ id: 'card', placement: 'here', endMark: 'x',
      ...(title ? { numbering: { label: 'Lemma', placement: 'runIn' as const } } : {}),
      padding: { left: pt(9), right: pt(9), top: pt(12), bottom: pt(9) } }],
  };
  const doc = buildDocument({ markdown }, config, createMeasurementCache());
  return { doc, markdown };
}

describe('proof marks are insertion points (#2657)', () => {
  for (const [body, width] of [['Inside🦉', 116], ['> Inside🦉', 116], ['**Inside.**', 110], ['- Inside🦉', 130]] as const) {
    it('keeps the last source unit with ' + body, () => {
      const { doc, markdown } = compose(body, width);
      const b = doc.blocks.find(b => b.statementEdges?.tail)!;
      const end = markdown.indexOf(body) + body.length;
      const mark = b.lines.at(-1)!;
      const text = b.lines.at(-2)!;
      expect(mark.text).toBe('x');
      expect(b.sourceMap!.slice(-2)).toEqual([end, end]);
      expect([text.sourceEnd, mark.sourceStart, mark.sourceEnd]).toEqual([end, end, end]);
      for (const x of [mark.bbox.x, mark.bbox.x + mark.bbox.width - 6, mark.bbox.x + mark.bbox.width - 1]) {
        expect(caretAt(doc, b.pageIndex, x, mark.bbox.y + 3)?.offset).toBe(end);
      }
      const caret = caretRect(doc, end)!;
      expect(caret.from.y).toBe(text.bbox.y);
      expect(caret.from.x).toBeCloseTo(text.bbox.x + text.bbox.width);
      const start = markdown.indexOf(body.includes('🦉') ? '🦉' : '.**');
      const selected = rangeRects(doc, { start, end });
      expect(selected.length).toBe(1);
      expect(selected[0]!.rect.y).toBe(text.bbox.y);
      expect(selected[0]!.rect.width).toBeGreaterThan(0);
    });
  }

  it('selects only authored words between two generated runs', () => {
    const { doc, markdown } = compose('Inside.', 390, true);
    const b = doc.blocks.find(b => b.statementEdges?.tail)!;
    const start = markdown.indexOf('Inside.');
    const end = start + 'Inside.'.length;
    const [line] = b.lines;
    expect(line!.text).toBe('Lemma\u00a01. Inside. x');
    const [part] = rangeRects(doc, { start, end });
    expect(part!.rect.x).toBeGreaterThan(line!.bbox.x);
    expect(part!.rect.width).toBeCloseTo('Inside.'.length * 7);
    expect(part!.rect.x + part!.rect.width).toBeCloseTo(caretRect(doc, end)!.from.x);
  });
});
