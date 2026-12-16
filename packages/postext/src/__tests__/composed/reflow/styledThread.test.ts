// A story threaded between frames set in different styles (#2275): the
// receiving frame breaks the paragraph or list item it goes on with into
// other lines than the frame that began it (tighter or looser tracking,
// other padding, list indent or first-line indent). It goes on at the
// first word the first frame did not set, so every word is set once and
// in order, in print and under editing.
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
const pt = (value: number) => ({ value, unit: 'pt' as const });

const PAGE: PostextConfig = {
  page: { width: mm(200), height: mm(260), margins: { top: mm(20), bottom: mm(20), left: mm(20), right: mm(20) } } as never,
  headings: { balancing: { enabled: false }, levels: [{ level: 1, breakBefore: { enabled: false } }] } as never,
  bodyText: { hyphenation: { enabled: false } } as never,
};

const words = (n: number, w: string): string[] => Array.from({ length: n }, (_, i) => `${w}${String(i).padStart(3, '0')}`);
const INTRO = words(12, 'p');
const ITEM_A = words(150, 'a');
const ITEM_B = words(80, 'b');
const ALL = [...INTRO, ...ITEM_A, ...ITEM_B];

/** The words the story's text blocks print, in reading order. */
function laid(doc: VDTDocument): string[] {
  const pieces: VDTBlock[] = doc.blocks.filter((b) => (b.type === 'paragraph' || b.type === 'listItem') && b.lines.length > 0);
  pieces.sort((a, b) => (a.sourceStart ?? 0) - (b.sourceStart ?? 0) || (a.lines[0]?.sourceStart ?? 0) - (b.lines[0]?.sourceStart ?? 0));
  return pieces.flatMap((b) => b.lines.flatMap((l) => l.text.split(/\s+/).filter((w) => /^[pab]\d{3}$/.test(w))));
}

/** The laid pieces of the list item whose words start with `w`. */
const piecesOf = (doc: VDTDocument, w: string): VDTBlock[] =>
  doc.blocks.filter((b) => b.type === 'listItem' && b.lines.some((l) => new RegExp(`\\b${w}\\d{3}\\b`).test(l.text)));

type Look = Record<string, unknown>;
type Variant = { name: string; sender?: Look; receiver?: Look };
const body = (extra: Look): Look => ({ body: { textAlign: 'left', ...extra } });
const VARIANTS: Variant[] = [
  { name: 'tighter tracking in the receiver', receiver: body({ letterSpacing: { unit: 'em', value: -0.08 } }) },
  { name: 'tighter tracking in the sender', sender: body({ letterSpacing: { unit: 'em', value: -0.08 } }) },
  { name: 'looser tracking in the receiver', receiver: body({ letterSpacing: { unit: 'em', value: 0.1 } }) },
  { name: 'more padding in the receiver', receiver: { padding: { left: pt(30), right: pt(30), top: pt(0), bottom: pt(0) } } },
  { name: 'a deeper list indent in the receiver', receiver: { lists: { indent: pt(40) } } },
  { name: 'a deeper list indent in the sender', sender: { lists: { indent: pt(40) } } },
  { name: 'a first-line indent in the receiver', receiver: body({ firstLineIndent: pt(40) }) },
];

function config(v: Variant, template: PageTemplate[], justify: boolean): PostextConfig {
  const look = (extra?: Look): Look => {
    const b = (extra?.body ?? {}) as Look;
    return { ...extra, body: { ...b, textAlign: justify ? 'justify' : 'left' } };
  };
  return {
    ...PAGE,
    pageTemplates: template,
    calloutStyles: [{ id: 'sender', ...look(v.sender) }, { id: 'receiver', ...look(v.receiver) }],
  } as PostextConfig;
}

const text = (ordered: boolean): string => {
  const m = ordered ? ['1.', '2.'] : ['-', '-'];
  return `${INTRO.join(' ')}\n\n${m[0]} ${ITEM_A.join(' ')}\n${m[1]} ${ITEM_B.join(' ')}`;
};

// The story starts in `a` and goes on on the next page, in `b`.
const nextPage: PageTemplate[] = [
  { id: 'first', area: 'trim', header: false, footer: false, frames: [{ name: 'a', style: 'sender', width: mm(30), minHeight: mm(40), maxHeight: mm(40), overflow: { continueIn: 'page:next#b', mark: false }, placement: { anchor: { to: 'container', edge: 'top-left' } } }] },
  { id: 'second', area: 'trim', header: false, footer: false, frames: [{ name: 'b', style: 'receiver', width: mm(30), minHeight: mm(200), maxHeight: mm(200), placement: { anchor: { to: 'container', edge: 'top-left' } } }] },
] as never;
const nextPageMd = (ordered: boolean) => `::::page{template="first"}\n\n:::frame{slot="a"}\n${text(ordered)}\n:::\n\n::::\n\n::::page{template="second" id="next"}\n\n::::\n`;

// A chain of three frames on one page, each in its own style.
const chain: PageTemplate[] = [{ id: 't', frames: [
  { name: 'a', flow: true, next: 'b', style: 'sender', width: mm(30), height: mm(30), placement: { anchor: { to: 'container', edge: 'top-left' } } },
  { name: 'b', next: 'c', style: 'receiver', width: mm(30), height: mm(30), placement: { anchor: { to: '#a', edge: 'below' }, offset: { y: mm(5) } } },
  { name: 'c', width: mm(30), height: mm(150), placement: { anchor: { to: '#b', edge: 'below' }, offset: { y: mm(5) } } },
] }] as never;
const chainMd = (ordered: boolean) => `::::page{template="t"}\n${text(ordered)}\n::::`;

describe('a story threaded between frames of different styles (#2275)', () => {
  for (const v of VARIANTS) {
    for (const justify of [false, true]) {
      for (const editing of [false, true]) {
        const tail = `${justify ? ', justified' : ''}${editing ? ', under editing' : ''}`;
        it(`keeps every word once with ${v.name}, onto the next page${tail}`, () => {
          const doc = buildDocument({ markdown: nextPageMd(false), ...(editing ? { editing: true } : {}) }, config(v, nextPage, justify), createMeasurementCache());
          expect(doc.pages.length).toBeGreaterThan(1);
          // The first item is cut across the pages.
          expect(piecesOf(doc, 'a').length).toBeGreaterThanOrEqual(2);
          expect(laid(doc)).toEqual(ALL);
        });
        it(`keeps every word once with ${v.name}, along a chain of three frames${tail}`, () => {
          const doc = buildDocument({ markdown: chainMd(false), ...(editing ? { editing: true } : {}) }, config(v, chain, justify), createMeasurementCache());
          // The first item is cut in each of the three frames.
          expect(piecesOf(doc, 'a').length).toBe(3);
          expect(laid(doc)).toEqual(ALL);
        });
      }
    }
  }

  it('cuts inside a list item without a second marker, and numbers the next item as written', () => {
    const v = VARIANTS[0]!;
    const doc = buildDocument({ markdown: nextPageMd(true) }, config(v, nextPage, false), createMeasurementCache());
    expect(laid(doc)).toEqual(ALL);
    const items = doc.blocks.filter((b) => b.type === 'listItem' && b.lines.length > 0);
    // The first item is cut across the pages: its head carries the
    // marker, its rest none; the second item is numbered 2.
    const firstItem = piecesOf(doc, 'a');
    expect(firstItem.length).toBe(2);
    expect(firstItem.filter((b) => b.bulletText !== undefined).length).toBe(1);
    const second = items.find((b) => b.lines.some((l) => l.text.includes('b000')))!;
    expect(second.bulletText).toBe('2.');
  });

  it('carries where the text goes on in the cut', () => {
    const v = VARIANTS[0]!;
    const doc = buildDocument({ markdown: nextPageMd(false) }, config(v, nextPage, false), createMeasurementCache());
    const pieces = piecesOf(doc, 'a');
    expect(pieces.length).toBe(2);
    // The receiving piece starts at the word right after the sender's last.
    const senderLast = pieces[0]!.lines[pieces[0]!.lines.length - 1]!;
    const receiverFirst = pieces[1]!.lines[0]!;
    expect(receiverFirst.plainStart).toBeGreaterThan(senderLast.plainStart!);
    expect(receiverFirst.sourceStart).toBe(senderLast.sourceEnd! + 1);
  });
});
