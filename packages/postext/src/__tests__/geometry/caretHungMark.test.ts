// #1832: a full stop or a comma that ends a full line hangs past the
// measure (`cjk.hangingPunctuation`), outside its block's box. The caret
// after it stands at the mark's far edge, and a point there answers it.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect } from '../../geometry/index.js';
import { pageToFlow } from '../../vdt.js';
import type { CaretLine, PostextConfig, VDTBlock, VDTDocument, VDTLine } from '../../index.js';

// CJK characters 16 px (1 em at 16 px), a space 4 px, anything else 8 px.
const adv = (s: string): number => {
  let w = 0;
  for (const ch of s) w += ch === ' ' ? 4 : ch.codePointAt(0)! >= 0x2e80 ? 16 : 8;
  return w;
};
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; letterSpacing: string; measureText(s: string): { width: number } } {
    return { font: '', letterSpacing: '0px', measureText: (s: string) => ({ width: adv(s) }) };
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
// 72 dpi: 1 pt = 1 px. Lines of eleven characters, so a mark often ends one.
const CONFIGS: Record<string, PostextConfig> = {
  'a horizontal line': {
    locale: 'zh-Hans',
    page: { width: pt(216), height: pt(600), dpi: 72, margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
    layout: { layoutType: 'single' },
  },
  'a vertical column': {
    locale: 'ja',
    page: { width: pt(600), height: pt(216), dpi: 72, margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
    layout: { layoutType: 'single', writingMode: 'vertical-rl' },
  },
};
const config = (name: string): PostextConfig => ({
  ...CONFIGS[name]!,
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: { fontSize: pt(16), lineHeight: pt(24), textAlign: 'justify', firstLineIndent: pt(0), hyphenation: { enabled: false } },
  cjk: { hangingPunctuation: 'force' },
});

// Sentences of eleven characters and a mark: the mark closes a full line.
const SENTENCES = ['私はその人を常に先生と', '是れは世間を憚かる遠慮', '其方が私に取つて自然だ', '私は其人の記憶を呼び起', '筆を執つても心持は同じ'];
const MARKDOWN = `${SENTENCES.map((s, i) => `${s}${i % 2 === 0 ? '。' : '、'}`).join('')}\n\n次の段落である。\n`;

const place = (c: CaretLine | null): string => (c ? `${c.pageIndex}:${c.from.x.toFixed(2)},${c.from.y.toFixed(2)},${c.to.x.toFixed(2)},${c.to.y.toFixed(2)}` : 'none');

/** The points the whole-book check clicks at for a caret: its middle,
 *  then a quarter of a pixel to either side of it along the line. */
function clicks(c: CaretLine): { x: number; y: number }[] {
  const length = Math.hypot(c.to.x - c.from.x, c.to.y - c.from.y) || 1;
  const along = { x: -(c.to.y - c.from.y) / length, y: (c.to.x - c.from.x) / length };
  return [0, 0.25, -0.25].map((step) => ({ x: (c.from.x + c.to.x) / 2 + along.x * step, y: (c.from.y + c.to.y) / 2 + along.y * step }));
}

for (const name of Object.keys(CONFIGS)) {
  for (const editing of [false, true]) {
    describe(`the caret after a mark that hangs past the end of ${name}${editing ? ', editing' : ''} (#1832)`, () => {
      const doc: VDTDocument = buildDocument({ markdown: MARKDOWN, ...(editing ? { editing: true } : {}) }, config(name), createMeasurementCache());
      const block: VDTBlock = doc.blocks.find((b) => b.type === 'paragraph')!;
      const hung: VDTLine[] = block.lines.filter((l) => l.segments?.[l.segments.length - 1]?.hangs);
      /** The Markdown offset after the mark that ends `line`. */
      const after = (line: VDTLine): number => block.sourceMap![line.plainEnd! - 1 - (block.plainPrefixLen ?? 0)]! + 1;

      it('lines end in a mark that hangs outside the block', () => {
        expect(hung.length).toBeGreaterThan(1);
        for (const line of hung) {
          expect(MARKDOWN[after(line) - 1]).toMatch(/[。、]/);
          const caret = caretRect(doc, after(line))!;
          // Past the block's edge along the line, by the mark's width.
          const flow = pageToFlow(doc.pages[0]!, caret.from.x, caret.from.y);
          expect(flow.x).toBeCloseTo(block.bbox.x + block.bbox.width + line.segments![line.segments!.length - 1]!.width, 3);
        }
      });

      it('a point on the caret after the mark answers its offset', () => {
        for (const line of hung) {
          const offset = after(line);
          const caret = caretRect(doc, offset)!;
          for (const point of clicks(caret).slice(0, 1).concat(clicks(caret).slice(2))) {
            const hit = caretAt(doc, 0, point.x, point.y);
            expect(hit, `offset ${offset} at ${point.x.toFixed(2)}, ${point.y.toFixed(2)}`).not.toBeNull();
            expect(place(caretRect(doc, hit!.offset, hit!.affinity ? { affinity: hit!.affinity } : undefined)), `offset ${offset}`).toBe(place(caret));
          }
        }
      });

      it('a point on the left half of the mark answers the offset before it', () => {
        for (const line of hung) {
          const [a, b] = [caretRect(doc, after(line) - 1)!, caretRect(doc, after(line))!];
          const x = (a.from.x + a.to.x) / 2 + ((b.from.x + b.to.x) / 2 - (a.from.x + a.to.x) / 2) * 0.25;
          const y = (a.from.y + a.to.y) / 2 + ((b.from.y + b.to.y) / 2 - (a.from.y + a.to.y) / 2) * 0.25;
          expect(caretAt(doc, 0, x, y)?.offset).toBe(after(line) - 1);
        }
      });

      it('every caret of the paragraph is answered by a click on it', () => {
        for (let offset = block.sourceStart!; offset <= block.sourceEnd!; offset++) {
          const caret = caretRect(doc, offset)!;
          const back = clicks(caret).map((p) => caretAt(doc, 0, p.x, p.y)).filter((hit) => hit !== null)
            .map((hit) => (hit.offset === offset ? place(caret) : place(caretRect(doc, hit.offset, hit.affinity ? { affinity: hit.affinity } : undefined))));
          expect(back, `offset ${offset}`).toContain(place(caret));
        }
      });

      it('a point past the mark, off the text, answers nothing', () => {
        const [a, b] = [caretRect(doc, after(hung[0]!) - 1)!, caretRect(doc, after(hung[0]!))!];
        const middle = (c: CaretLine) => ({ x: (c.from.x + c.to.x) / 2, y: (c.from.y + c.to.y) / 2 });
        // Half the mark's width further along the line than the caret.
        const far = { x: middle(b).x + (middle(b).x - middle(a).x) / 2, y: middle(b).y + (middle(b).y - middle(a).y) / 2 };
        expect(caretAt(doc, 0, far.x, far.y)).toBeNull();
      });
    });
  }
}
