import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFRef, PDFString } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// #2277: the bookmarks list the headings of a composed page's frames and of
// a floated box, as they list those of the running text: in reading order,
// each once, a hidden one too; in a PDF/UA-2 file each opens its heading's
// own element.

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const fontProvider = async () => new Uint8Array(fontBytes);
const face = fontkit.create(fontBytes);
class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    const sizePx = parseFontString(this.font)?.sizePx ?? 16;
    return { width: (face.layout(s).advanceWidth / face.unitsPerEm) * sizePx };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const mm = (value: number) => ({ value, unit: 'mm' as const });
const config: PostextConfig = {
  locale: 'en-us',
  page: { width: pt(360), height: pt(500), margins: { top: pt(36), bottom: pt(36), left: pt(30), right: pt(30) } },
  header: { elements: [] },
  footer: { elements: [] },
  calloutStyles: [{ id: 'note' }],
  pageTemplates: [
    // The issue's sheet: one flow frame, 240 pt wide.
    { id: 'sheet', area: 'trim', header: false, footer: false, frames: [{ name: 'story', flow: true, width: pt(240), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(30), y: pt(36) } } }] },
    // A flow frame and a slot beside it.
    { id: 'pair', frames: [{ name: 'story', flow: true, width: mm(60) }, { name: 'side', width: mm(40), placement: { anchor: { to: '#story', edge: 'right' } } }] },
    // A box whose story goes on over the pages added after it.
    { id: 'long', overflowTemplate: 'more', frames: [{ name: 'box', height: mm(40), overflow: { continueIn: 'next-page' } }] },
    { id: 'more', frames: [{ name: 'box' }] },
  ],
} as PostextConfig;

interface Entry { title: string; depth: number; page: number; elem?: PDFDict }

async function bookmarks(markdown: string, pdfua2 = false): Promise<{ entries: Entry[]; pdf: PDFDocument }> {
  const cfg = pdfua2 ? { ...config, pdfGeneration: { conformance: ['pdfua-2'] } } as PostextConfig : config;
  const doc = buildDocument({ markdown, metadata: { title: 'Bookmarks in frames' } }, cfg);
  const pdf = await PDFDocument.load(await renderToPdf(doc, { fontProvider, ...(pdfua2 ? {} : { accessible: false }) }));
  const pages = pdf.getPages();
  const entries: Entry[] = [];
  const walk = (first: PDFDict | undefined, depth: number): void => {
    for (let item = first; item; item = item.lookupMaybe(PDFName.of('Next'), PDFDict)) {
      const title = item.get(PDFName.of('Title'));
      const action = item.lookupMaybe(PDFName.of('A'), PDFDict);
      const dest = action ? action.lookup(PDFName.of('D'), PDFArray) : item.lookup(PDFName.of('Dest'), PDFArray);
      const sd = action?.lookupMaybe(PDFName.of('SD'), PDFArray);
      entries.push({
        title: title instanceof PDFHexString || title instanceof PDFString ? title.decodeText() : '',
        depth,
        page: pages.findIndex((p) => p.ref === dest.get(0)),
        ...(sd ? { elem: pdf.context.lookup(sd.get(0) as PDFRef, PDFDict) } : {}),
      });
      walk(item.lookupMaybe(PDFName.of('First'), PDFDict), depth + 1);
    }
  };
  const outlines = pdf.catalog.lookupMaybe(PDFName.of('Outlines'), PDFDict);
  walk(outlines?.lookupMaybe(PDFName.of('First'), PDFDict), 1);
  return { entries, pdf };
}

const listed = (entries: Entry[]) => entries.map((e) => [e.depth, e.title, e.page + 1]);
const words = (n: number, tag: string) => `${Array.from({ length: n }, (_, i) => `${tag}${i}`).join(' ')}.`;

describe('bookmarks of headings in frames and floated boxes (#2277)', () => {
  it('a flow frame’s heading, visible or hidden, gives one level-1 entry on page 1', async () => {
    for (const heading of ['# Chapter One', '# Chapter One {hidden=true}']) {
      const { entries } = await bookmarks(`::::page{template="sheet"}\n\n${heading}\n\nThe first line of the text.\n\n::::`);
      expect(listed(entries)).toEqual([[1, 'Chapter One', 1]]);
    }
  }, 60_000);

  it('a flow frame and a slot frame keep the source order', async () => {
    const md = '::::page{template="pair"}\n\n# Chapter One\n\nThe text of the story.\n\n## Method\n\nMore of the story.\n\n:::frame{slot="side"}\n## Aside\n\nBeside the story.\n:::\n\n::::';
    const { entries } = await bookmarks(md);
    expect(listed(entries)).toEqual([[1, 'Chapter One', 1], [2, 'Method', 1], [2, 'Aside', 1]]);
  }, 60_000);

  it('a story continued on the pages after its own lists each heading once', async () => {
    const md = ['::::page{template="long"}', ':::frame{slot="box"}', '## Opening', '', words(120, 'a'), '', '## Second', '', words(200, 'b'), '', '## Third', '', words(60, 'c'), ':::', '::::'].join('\n');
    const { entries, pdf } = await bookmarks(md);
    expect(pdf.getPageCount()).toBeGreaterThan(1);
    expect(entries.map((e) => e.title)).toEqual(['Opening', 'Second', 'Third']);
    expect(entries[2]!.page).toBeGreaterThan(0);
  }, 60_000);

  it('a floated box’s heading has its entry, in reading order', async () => {
    const md = `# Start\n\n${words(20, 's')}\n\n:::callout{type="note" placement="top"}\n## Floated\n\nIn the box.\n:::\n\n${words(20, 'm')}\n\n## Later\n\nEnd.`;
    const { entries } = await bookmarks(md);
    expect(listed(entries)).toEqual([[1, 'Start', 1], [2, 'Floated', 1], [2, 'Later', 1]]);
  }, 60_000);

  it('PDF/UA-2: each entry opens its own heading’s element', async () => {
    // A hidden heading first: counting the page's headings would send
    // "Chapter One" to the heading after it.
    const md = '::::page{template="pair"}\n\n# Prelude {hidden=true}\n\n# Chapter One\n\nThe text of the story.\n\n:::frame{slot="side"}\n## Aside\n\nBeside the story.\n:::\n\n::::';
    const { entries } = await bookmarks(md, true);
    expect(entries.map((e) => e.title)).toEqual(['Prelude', 'Chapter One', 'Aside']);
    const type = (e: Entry) => (e.elem?.get(PDFName.of('S')) as PDFName | undefined)?.decodeText();
    const chapter = entries[1]!;
    const aside = entries[2]!;
    expect(['H1', 'Title']).toContain(type(chapter));
    expect(type(aside)).toBe('H2');
    expect(chapter.elem).not.toBe(aside.elem);
  }, 60_000);
});
