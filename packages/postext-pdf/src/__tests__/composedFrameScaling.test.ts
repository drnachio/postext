import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { inflateSync } from 'node:zlib';
import { PDFArray, PDFDict, PDFDocument, PDFName, PDFRawStream, PDFRef } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PageTemplate, PostextConfig, VDTBlock, VDTDocument } from 'postext';
type TemplateFrame = NonNullable<PageTemplate['frames']>[number];
type CalloutStyle = NonNullable<PostextConfig['calloutStyles']>[number];
import { renderToPdf } from '../pdf-backend/index.js';
import { StructTree } from '../pdf-backend/structure/tagging.js';
import { StructureFlow } from '../pdf-backend/structure/structureFlow.js';
import { parseFontString } from '../fontString.js';

// #2402: exporting composed pages with many frames (250 frames/page × N pages)
// used to scale quadratically in `StructureFlow.readFloat` because every frame
// scanned `root.kids` in `lastHeadingIn` and `orderedPlace`. Indexing
// `root.kids` (`RootIndex`) brings PDF export back to linear scaling while
// preserving page counts, painted text counts, reading order, and heading
// level clamping.

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const fontProvider = async () => new Uint8Array(fontBytes);
const face = fontkit.create(fontBytes);

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    const sizePx = parseFontString(this.font)?.sizePx ?? 16;
    const run = face.layout(s);
    return { width: (run.advanceWidth / face.unitsPerEm) * sizePx };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const zero = { top: pt(0), right: pt(0), bottom: pt(0), left: pt(0) };

/** Build the synthetic composed-page benchmark from #2402: `pages` pages
 *  reusing one template with `framesPerPage` frames each, `text` per frame. */
function buildFrameGrid(pages: number, framesPerPage = 250, text = 'Test'): VDTDocument {
  const frames: TemplateFrame[] = [];
  const body: string[] = [];
  for (let k = 0; k < framesPerPage; k++) {
    frames.push({
      name: `f${k}`,
      style: 'plain',
      placement: {
        anchor: { to: 'container', edge: 'top-left' },
        offset: { x: pt(10 + (k % 10) * 60), y: pt(10 + Math.floor(k / 10) * 30) },
      },
      width: pt(55),
      minHeight: pt(22),
    });
    body.push(`:::frame{slot="f${k}"}\n${text}\n:::\n\n`);
  }
  const markup = `::::page{template="sheet"}\n\n${body.join('')}::::\n\n`;
  const template: PageTemplate = { id: 'sheet', area: 'trim', header: false, footer: false, frames };
  const textStyle = { fontFamily: 'Lora', fontSize: pt(12), lineHeight: pt(16) };
  const style: CalloutStyle = { id: 'plain', body: textStyle, padding: zero, backgroundEnabled: false, border: { enabled: false } };
  const config: PostextConfig = {
    locale: 'en',
    page: { sizePreset: 'custom', width: pt(620), height: pt(806), margins: zero },
    pageTemplates: [template],
    bodyText: textStyle,
    calloutStyles: [style],
    header: { elements: [] },
    footer: { elements: [] },
  };
  return buildDocument({ markdown: markup.repeat(pages) }, config);
}

/** Inflated content stream of `pageIndex`. */
function pageStream(pdf: PDFDocument, pageIndex: number): string {
  const contents = pdf.getPage(pageIndex).node.get(PDFName.of('Contents'));
  const refs = contents instanceof PDFArray ? contents.asArray() : contents ? [contents] : [];
  let out = '';
  for (const ref of refs) {
    const stream = pdf.context.lookup(ref);
    if (!(stream instanceof PDFRawStream)) continue;
    const filter = stream.dict.get(PDFName.of('Filter'));
    const bytes = filter ? inflateSync(stream.contents) : stream.contents;
    out += Buffer.from(bytes).toString('latin1');
  }
  return out;
}

/** Count painted characters on a page by summing hex-encoded 2-byte CID glyphs
 *  inside `Tj` / `TJ` text-showing operators (CID fonts use 4 hex digits per
 *  glyph). */
function paintedGlyphCount(stream: string): number {
  let glyphs = 0;
  // Match `<HEX> Tj` and `[ ... <HEX> ... ] TJ`.
  for (const m of stream.matchAll(/<([0-9A-Fa-f]+)>\s*Tj/g)) {
    glyphs += Math.floor(m[1]!.length / 4);
  }
  for (const m of stream.matchAll(/\[([^\]]*)\]\s*TJ/g)) {
    for (const h of m[1]!.matchAll(/<([0-9A-Fa-f]+)>/g)) {
      glyphs += Math.floor(h[1]!.length / 4);
    }
  }
  return glyphs;
}

interface Elem { type: string; kids: Elem[] }

function readElem(pdf: PDFDocument, ref: PDFRef): Elem {
  const dict = pdf.context.lookup(ref, PDFDict);
  const elem: Elem = { type: (dict.get(PDFName.of('S')) as PDFName).decodeText(), kids: [] };
  const k = dict.get(PDFName.of('K'));
  for (const kid of k instanceof PDFArray ? k.asArray() : k ? [k] : []) {
    if (kid instanceof PDFRef) elem.kids.push(readElem(pdf, kid));
  }
  return elem;
}

function readStructRoot(pdf: PDFDocument): Elem {
  const treeRoot = pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
  return readElem(pdf, (treeRoot.get(PDFName.of('K')) as PDFArray).get(0) as PDFRef);
}

describe('composed pages with many frames scale linearly in PDF export (#2402)', () => {
  it('preserves page counts, painted text counts, and linear export time when tripling pages', async () => {
    const framesPerPage = 250;
    const charsPerFrame = 4; // "Test"
    const expectedCharsPerPage = framesPerPage * charsPerFrame;

    // Warm up JIT and font loading on a small document before timing.
    const warmup = buildFrameGrid(2, framesPerPage);
    await renderToPdf(warmup, { fontProvider });

    const docSmall = buildFrameGrid(12, framesPerPage);
    const docLarge = buildFrameGrid(36, framesPerPage);

    const t0 = performance.now();
    const bytesSmall = await renderToPdf(docSmall, { fontProvider });
    const msSmall = performance.now() - t0;

    const t1 = performance.now();
    const bytesLarge = await renderToPdf(docLarge, { fontProvider });
    const msLarge = performance.now() - t1;

    // Verify page count, structure count, and painted text count on every page.
    for (const [pages, bytes] of [[12, bytesSmall], [36, bytesLarge]] as const) {
      const pdf = await PDFDocument.load(bytes);
      expect(pdf.getPageCount()).toBe(pages);

      const treeRoot = pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
      const docDict = pdf.context.lookup((treeRoot.get(PDFName.of('K')) as PDFArray).get(0), PDFDict);
      const rootKids = docDict.get(PDFName.of('K')) as PDFArray;
      expect(rootKids.size()).toBe(pages * framesPerPage);

      for (let p = 0; p < pages; p++) {
        expect(paintedGlyphCount(pageStream(pdf, p))).toBe(expectedCharsPerPage);
      }
    }

    // Tripling pages from 12 (3,000 frames) to 36 (9,000 frames) must scale
    // linearly (~3x), nowhere near quadratic (9x). Allow headroom for CI jitter.
    const ratio = msLarge / Math.max(msSmall, 1);
    expect(ratio).toBeLessThan(5.5);
  }, 60_000);

  it('keeps reading order and heading clamping across multi-layer composed pages and multiple chapters', async () => {
    const frames: TemplateFrame[] = [
      { name: 'a', style: 'plain', layer: 1, placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(10), y: pt(10) } }, width: pt(200), minHeight: pt(60) },
      { name: 'b', style: 'plain', layer: 2, placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(220), y: pt(10) } }, width: pt(200), minHeight: pt(60) },
      { name: 'c', style: 'plain', layer: 1, placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(10), y: pt(90) } }, width: pt(200), minHeight: pt(60) },
      { name: 'd', style: 'plain', layer: 2, placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(220), y: pt(90) } }, width: pt(200), minHeight: pt(60) },
    ];
    const template: PageTemplate = { id: 'layered', area: 'trim', header: false, footer: false, frames };
    const textStyle = { fontFamily: 'Lora', fontSize: pt(12), lineHeight: pt(16) };
    const style: CalloutStyle = { id: 'plain', body: textStyle, padding: zero, backgroundEnabled: false, border: { enabled: false } };
    const config: PostextConfig = {
      locale: 'en',
      page: { sizePreset: 'custom', width: pt(450), height: pt(200), margins: zero },
      pageTemplates: [template],
      bodyText: textStyle,
      calloutStyles: [style],
      headings: { levels: [{ level: 1, breakBefore: { enabled: false } }] },
      header: { elements: [] },
      footer: { elements: [] },
    };
    // Markdown order: a (H1), b (H3 -> clamped to H2 after a's H1), c (P), d (H4 -> clamped to H3 after b's H2).
    // Paint order: layer 1 (a, c), then layer 2 (b, d).
    const pageMd = [
      '::::page{template="layered"}',
      ':::frame{slot="a"}\n# Title\n:::',
      ':::frame{slot="b"}\n### Sub\n:::',
      ':::frame{slot="c"}\nBody.\n:::',
      ':::frame{slot="d"}\n#### Deep\n:::',
      '::::',
      '',
    ].join('\n\n');
    const ch1 = buildDocument({ markdown: pageMd }, config);
    const ch2 = buildDocument({ markdown: pageMd }, config);
    const bytes = await renderToPdf([ch1, ch2], { fontProvider });
    const pdf = await PDFDocument.load(bytes);
    expect(pdf.getPageCount()).toBe(2);
    const root = readStructRoot(pdf);
    const shape = (e: Elem): string => `${e.type}(${e.kids.map(shape).join(' ')})`;
    expect(root.kids.map(shape)).toEqual([
      'Div(H1())',
      'Div(H2())',
      'Div(P())',
      'Div(H3())',
      'Div(H1())',
      'Div(H2())',
      'Div(P())',
      'Div(H3())',
    ]);
  }, 60_000);

  it('handles interleaved ordered/unordered floats, heading shifts, readInto, and root dissolve', async () => {
    const pdfDoc = await PDFDocument.create();
    const tree = new StructTree(pdfDoc, { title: 'Test', producer: 'p', creatorTool: 'c' });
    const flow = new StructureFlow(tree);
    const makeBlock = (id: string, type: VDTBlock['type'], extra: Partial<VDTBlock> = {}): VDTBlock => ({
      id,
      type,
      pageIndex: 0,
      columnIndex: 0,
      bbox: { x: 0, y: 0, width: 100, height: 12 },
      lines: [],
      dirty: false,
      snappedToGrid: false,
      fontString: '12px Lora',
      color: '#000000',
      textAlign: 'left',
      ...extra,
    });

    // Ordered float before any flow block, then an unordered float before flow, then another ordered run.
    flow.readFloat(makeBlock('pre1', 'paragraph', { contentIndex: 1 }), () => {
      flow.blockElem(makeBlock('pre1', 'paragraph', { contentIndex: 1, containerId: 1 }));
    }, 1);
    flow.readFloat(makeBlock('preUnordered', 'paragraph', { contentIndex: 2 }), () => {
      flow.blockElem(makeBlock('preUnordered', 'paragraph', { contentIndex: 2 }));
    });
    flow.readFloat(makeBlock('pre2b', 'paragraph', { contentIndex: 4 }), () => {
      flow.blockElem(makeBlock('pre2b', 'paragraph', { contentIndex: 4, containerId: 2 }));
    }, 4);
    flow.readFloat(makeBlock('pre2a', 'paragraph', { contentIndex: 3 }), () => {
      flow.blockElem(makeBlock('pre2a', 'paragraph', { contentIndex: 3, containerId: 3 }));
    }, 3);

    // Flow heading H1 at contentIndex 10, then flow heading H2 at contentIndex 30.
    flow.blockElem(makeBlock('h1', 'heading', { contentIndex: 10, headingLevel: 1 }));
    flow.blockElem(makeBlock('h2', 'heading', { contentIndex: 30, headingLevel: 2 }));

    // Ordered float at readAt=20 anchored to h1, interleaved with unordered float anchored to h1,
    // followed by ordered float at readAt=15 (triggers fallback scan + heading clamping between H1 and H2).
    flow.readFloat(makeBlock('f20', 'heading', { contentIndex: 20 }), () => {
      flow.blockElem(makeBlock('f20', 'heading', { contentIndex: 20, headingLevel: 4, containerId: 20 }));
    }, 20);
    flow.readFloat(makeBlock('fUnordered', 'paragraph', { contentIndex: 22 }), () => {
      flow.blockElem(makeBlock('fUnordered', 'paragraph', { contentIndex: 22 }));
    });
    flow.readFloat(makeBlock('f15', 'heading', { contentIndex: 15 }), () => {
      flow.blockElem(makeBlock('f15', 'heading', { contentIndex: 15, headingLevel: 5, containerId: 15 }));
    }, 15);

    // readInto with a heading moved into a comic Div.
    const comicDiv = flow.comicPage();
    flow.readInto(comicDiv, () => {
      flow.blockElem(makeBlock('ch', 'heading', { headingLevel: 1 }));
    });

    // Dissolve a direct child of root, then place one more float to verify rebuild.
    const transient = tree.root.child('Link');
    transient.child('P');
    tree.dissolve(transient);
    flow.readFloat(makeBlock('afterDissolve', 'paragraph', { contentIndex: 35 }), () => {
      flow.blockElem(makeBlock('afterDissolve', 'paragraph', { contentIndex: 35, containerId: 35 }));
    }, 35);

    const kidTypes = tree.root.kids.map((k) => {
      if (k.kind !== 'elem') return '?';
      const inner = k.elem.kids.map((c) => (c.kind === 'elem' ? c.elem.type : '?')).join(',');
      return inner ? `${k.elem.type}(${inner})` : k.elem.type;
    });
    expect(kidTypes).toEqual([
      'Div(P)', // pre1
      'P', // preUnordered
      'Div(P)', // pre2a (readAt 3, before pre2b)
      'Div(P)', // pre2b (readAt 4)
      'H1', // h1 (contentIndex 10)
      'Div(H2)', // f15 (readAt 15, clamped between H1 and H2)
      'Div(H2)', // f20 (readAt 20, clamped between H1 and H2)
      'P', // fUnordered
      'H2', // h2 (contentIndex 30)
      'Div(P)', // afterDissolve (readAt 35, anchored to h2)
      'Div(H1)', // comicDiv with moved heading
      'P', // dissolved Link's child
    ]);
  });
});
