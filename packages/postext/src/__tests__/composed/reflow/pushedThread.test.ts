// A paragraph threaded from one frame to the next whose lines in the first
// frame are set short beside a frame that pushes the text (#1873): the
// next frame goes on after the last of them, so none of its text is lost
// or repeated at the jump, in print and under editing.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/build.js';
import { createMeasurementCache } from '../../../measure/index.js';
import type { PageTemplate } from '../../../composed/types.js';
import type { PostextConfig, VDTBlock, VDTDocument } from '../../../index.js';

// Deterministic text measurement stub (no DOM in the node test env): seven
// px per character, whatever the face.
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

const PAGE: PostextConfig = {
  page: { width: mm(200), height: mm(260), margins: { top: mm(20), bottom: mm(20), left: mm(20), right: mm(20) } } as never,
  headings: { balancing: { enabled: false }, levels: [{ level: 1, breakBefore: { enabled: false } }] } as never,
  bodyText: { hyphenation: { enabled: false } } as never,
};

const words = (n: number, w = 'word'): string => Array.from({ length: n }, (_, i) => `${w}${i}`).join(' ');
const STORY = words(260);

/** The words of the paragraph's pieces, in reading order, and how many
 *  pieces it was laid in. */
function laid(doc: VDTDocument): { words: string[]; pieces: number } {
  const pieces: VDTBlock[] = doc.blocks.filter((b) => b.type === 'paragraph' && b.lines.length > 0);
  pieces.sort((a, b) => (a.sourceStart ?? 0) - (b.sourceStart ?? 0));
  return { words: pieces.flatMap((b) => b.lines.flatMap((l) => l.text.split(/\s+/).filter(Boolean))), pieces: pieces.length };
}

/** The lines of the first piece set short beside the pushing frame. */
const shortLines = (doc: VDTDocument): number =>
  doc.blocks.filter((b) => b.type === 'paragraph').flatMap((b) => b.lines).filter((l) => l.measure?.wrap).length;

const md = `::::page{template="t"}\n${STORY}\n::::`;

describe('a paragraph threaded between frames beside a frame that pushes it (#1873)', () => {
  // The story starts in `a`, beside the photo that pushes its lines short,
  // and goes on in `b`, of the same width.
  const chained: PageTemplate = { id: 't', frames: [
    { name: 'a', flow: true, next: 'b', width: mm(80), height: mm(60), placement: { anchor: { to: 'container', edge: 'top-left' } } },
    { name: 'b', width: mm(80), height: mm(150), placement: { anchor: { to: '#a', edge: 'below' }, offset: { y: mm(5) } } },
    { name: 'photo', exclude: 'push', layer: 2, width: mm(30), height: mm(70), placement: { anchor: { to: '#a', edge: 'top-right' } } },
  ] };
  // The story goes on on a page the frame adds.
  const continued: PageTemplate = { id: 't', frames: [
    { name: 'a', flow: true, width: mm(80), height: mm(60), overflow: { continueIn: 'next-page' }, placement: { anchor: { to: 'container', edge: 'top-left' } } },
    { name: 'photo', exclude: 'push', layer: 2, width: mm(30), height: mm(70), placement: { anchor: { to: '#a', edge: 'top-right' } } },
  ] };

  for (const [name, template] of [['to the next frame of its chain', chained], ['to a page the frame adds', continued]] as const) {
    for (const editing of [false, true]) {
      it(`keeps every word ${name}${editing ? ', under editing' : ''}`, () => {
        const doc = buildDocument({ markdown: md, ...(editing ? { editing: true } : {}) }, { ...PAGE, pageTemplates: [template] }, createMeasurementCache());
        const { words: got, pieces } = laid(doc);
        // It is cut at the jump, and the lines before the cut are short.
        expect(pieces).toBeGreaterThan(1);
        expect(shortLines(doc)).toBeGreaterThan(0);
        expect(got).toEqual(STORY.split(' '));
        // Every word's offset is on a laid line, where its caret stands.
        const lines = doc.blocks.filter((b) => b.type === 'paragraph').flatMap((b) => b.lines);
        const body = md.indexOf(STORY);
        let at = body;
        for (const w of STORY.split(' ')) {
          expect(lines.some((l) => l.sourceStart! <= at && at < l.sourceEnd!), w).toBe(true);
          at += w.length + 1;
        }
      });
    }
  }
});

describe('the end of a fragment beside an exclusion (#2501)', () => {
  // At seven px per character the first twelve words end three lines
  // at full width and four beside the picture. The same source offset
  // must be looked up in the setting that will actually be printed.
  const text = Array.from({ length: 28 }, (_, i) => 'w' + String(i).padStart(3, '0')).join(' ');
  const markdown = '::::page{template=t}\n' + text + '\n::::';
  const px = (value: number) => ({ value, unit: 'px' as const });
  const start = markdown.indexOf(text);
  for (const width of [140, 105, 0]) {
    for (const editing of [false, true]) {
      it(`continues in ${width || 'a new page'} without dropping words (editing ${editing})`, () => {
        for (const push of [false, true]) {
          const template: PageTemplate = { id: 't', frames: [
            { name: 'a', flow: true, width: px(140), height: px(84),
              placement: { anchor: { to: 'container', edge: 'top-left' } },
              ...(width ? { next: 'b' } : { overflow: { continueIn: 'next-page' as const, mark: false } }) },
            { name: 'b', width: px(width || 140), height: px(450), placement: { anchor: { to: '#a', edge: 'below' } } },
            { name: 'picture', layer: 2, exclude: push ? 'push' : 'none', width: px(35), height: px(84),
              placement: { anchor: { to: '#a', edge: 'top-right' } } },
          ] };
          const doc = buildDocument({ markdown, editing }, {
            ...PAGE, pageTemplates: [template], layout: { wrap: { gap: px(0) } },
            bodyText: { ...PAGE.bodyText, fontSize: px(16), lineHeight: px(21), firstLineIndent: px(0),
              snapToGrid: false, textAlign: 'left', optimalLineBreaking: false },
          } as PostextConfig, createMeasurementCache());
          const pieces = doc.blocks.filter((b) => b.type === 'paragraph' && b.lines.length)
            .sort((a, b) => a.lines[0]!.sourceStart! - b.lines[0]!.sourceStart!);
          expect(laid(doc).words).toEqual(text.split(' '));
          expect(pieces.length).toBeGreaterThan(1);
          for (let i = 1; i < pieces.length; i++) {
            const end = pieces[i - 1]!.lines.at(-1)!.sourceEnd!;
            const next = pieces[i]!.lines[0]!.sourceStart!;
            expect(next).toBeGreaterThanOrEqual(end);
            expect(markdown.slice(end, next).trim()).toBe('');
          }
          if (push) {
            expect(pieces[0]!.lines).toHaveLength(4);
            expect(pieces[1]!.lines[0]!.sourceStart).toBe(start + text.indexOf('w012'));
          }
        }
      });
    }
  }
});
