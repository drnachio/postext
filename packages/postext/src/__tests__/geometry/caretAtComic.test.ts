// #1817: on a page that holds a comic strip, a click on the running text
// answers the text under it. The strip takes the clicks that fall on it:
// a balloon the ones on its letters, and the rest of the strip sends them
// to its lettering nearest the point. A comic page is all lettering.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect } from '../../geometry/index.js';
import { pageComics } from '../../comics/index.js';
import type { PostextConfig, Resource, VDTDocument } from '../../index.js';

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: s.length * 7 }) };
  }
};

const resources: Resource[] = [{ id: 'd1', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, bitmap: { fileId: 'file-d1', format: 'png', width: 1000, height: 1000 } }];
const para = (n: number, tag: string): string =>
  Array.from({ length: n }, (_, i) => `${tag} ${i} lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.`).join('\n\n');

const STRIPS: Record<string, string> = {
  'in the column': ':::strip{split="* | * | *"}',
  'at the head of the page': ':::strip{split="* | * | *" span=page placement=top}',
  'at the foot of the page': ':::strip{split="* | * | *" span=page placement=bottom}',
};
const SCRIPT = '\n::panel{art=d1}\nana: Morning to you!\n::panel\nbea: And to you.\n::panel\n:::';

const LAYOUTS: Record<string, PostextConfig> = {
  'one column': { page: { sizePreset: '17x24' }, layout: { layoutType: 'single' } },
  'two columns': { page: { sizePreset: '17x24' }, layout: { layoutType: 'double' } },
};

const build = (markdown: string, config: PostextConfig, editing: boolean): VDTDocument =>
  buildDocument({ markdown, resources, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

/** The page that holds the strip, and the strip on its sheet. */
function stripPage(doc: VDTDocument) {
  const pageIndex = doc.pages.findIndex((p) => pageComics(p).length > 0);
  return { pageIndex, comic: pageComics(doc.pages[pageIndex]!)[0]! };
}

const middle = (c: NonNullable<ReturnType<typeof caretRect>>) => ({ x: (c.from.x + c.to.x) / 2, y: (c.from.y + c.to.y) / 2 });

describe('a click on a page that holds a comic strip (#1817)', () => {
  for (const [where, fence] of Object.entries(STRIPS)) {
    for (const [columns, config] of Object.entries(LAYOUTS)) {
      for (const editing of [false, true]) {
        const name = `a strip ${where}, ${columns}${editing ? ', editing' : ''}`;
        const before = para(3, 'Before');
        const markdown = `${before}\n\n${fence}${SCRIPT}\n\n${para(4, 'After')}\n`;
        const strip = { start: markdown.indexOf(':::strip'), end: markdown.indexOf(':::', markdown.indexOf('bea:')) + 3 };

        it(`${name}: a click on the caret of the text answers that text`, () => {
          const doc = build(markdown, config, editing);
          const { pageIndex, comic } = stripPage(doc);
          expect(comic.balloons.length).toBe(2);
          let asked = 0;
          for (let offset = 0; offset <= markdown.length; offset += 7) {
            if (offset >= strip.start - 2 && offset <= strip.end + 2) continue;
            const c = caretRect(doc, offset, { affinity: 'downstream' });
            if (!c || c.pageIndex !== pageIndex) continue;
            asked++;
            const { x, y } = middle(c);
            const hit = caretAt(doc, pageIndex, x + 0.25, y);
            expect(hit, `offset ${offset}`).not.toBeNull();
            expect(hit!.blockId, `offset ${offset}`).toBe(c.blockId);
            expect(Math.abs(hit!.offset - offset), `offset ${offset}`).toBeLessThanOrEqual(1);
          }
          expect(asked).toBeGreaterThan(40);
        });

        it(`${name}: a click on a balloon's letters answers the balloon`, () => {
          const doc = build(markdown, config, editing);
          const { pageIndex, comic } = stripPage(doc);
          for (const words of ['Morning to you!', 'And to you.']) {
            const offset = markdown.indexOf(words) + 4;
            const c = caretRect(doc, offset)!;
            expect(c.pageIndex).toBe(pageIndex);
            const balloon = comic.balloons.find((b) => b.id === c.blockId)!;
            expect(balloon, words).toBeDefined();
            const { x, y } = middle(c);
            const hit = caretAt(doc, pageIndex, x, y)!;
            expect(hit.blockId).toBe(balloon.id);
            expect(Math.abs(hit.offset - offset)).toBeLessThanOrEqual(1);
          }
        });

        it(`${name}: a click on the strip, off its letters, answers its lettering nearest the point`, () => {
          const doc = build(markdown, config, editing);
          const { pageIndex, comic } = stripPage(doc);
          const f = comic.frame;
          const first = caretRect(doc, markdown.indexOf('Morning'))!;
          const second = caretRect(doc, markdown.indexOf('And to you'))!;
          // A corner of the strip on the side of each balloon.
          for (const [c, x] of [[first, f.x + 2], [second, f.x + f.width - 2]] as const) {
            const near = Math.abs(middle(c).x - x) < Math.abs(middle(c === first ? second : first).x - x);
            if (!near) continue;
            const hit = caretAt(doc, pageIndex, x, f.y + f.height - 2)!;
            expect(hit.blockId).toBe(c.blockId);
          }
          const hit = caretAt(doc, pageIndex, f.x + f.width / 2, f.y + f.height - 2);
          expect(comic.balloons.map((b) => b.id)).toContain(hit?.blockId);
        });
      }
    }
  }

  it('a comic page: a click anywhere on it answers its lettering nearest the point', () => {
    const markdown = `${para(1, 'Before')}\n\n:::page{split="* | *"}\n::panel{art=d1}\nana: Morning to you!\n::panel\nbea: And to you.\n:::\n\n${para(1, 'After')}\n`;
    const doc = build(markdown, LAYOUTS['one column']!, false);
    const pageIndex = doc.pages.findIndex((p) => p.comic);
    expect(pageIndex).toBeGreaterThanOrEqual(0);
    const page = doc.pages[pageIndex]!;
    const first = caretRect(doc, markdown.indexOf('Morning'))!;
    const second = caretRect(doc, markdown.indexOf('And to you'))!;
    const ids = [first.blockId, second.blockId];
    expect(new Set(ids).size).toBe(2);
    for (const c of [first, second]) {
      const { x, y } = middle(c);
      expect(caretAt(doc, pageIndex, x, y)!.blockId).toBe(c.blockId);
      // Far under the balloon's words, still on the page.
      expect(ids).toContain(caretAt(doc, pageIndex, x, page.height - 40)?.blockId);
    }
    // The page's margin is the comic's too.
    expect(ids).toContain(caretAt(doc, pageIndex, 3, 3)?.blockId);
    // And each side of the page goes to the balloon on that side.
    const [left, right] = middle(first).x < middle(second).x ? [first, second] : [second, first];
    expect(caretAt(doc, pageIndex, middle(left).x, middle(left).y + 60)!.blockId).toBe(left.blockId);
    expect(caretAt(doc, pageIndex, middle(right).x, middle(right).y + 60)!.blockId).toBe(right.blockId);
  });
});
