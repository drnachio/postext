import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFRef, PDFString } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PostextConfig, Resource } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// #1949: a list of tables (`:::toc{of="table"}`) is tagged as the contents
// are, a `TOC` with a `TOCI` per row, and it is a `TOC` of its own even
// right after the contents, with nothing between them.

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

const config: PostextConfig = {
  page: { width: pt(360), height: pt(300), margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) } },
  layout: { layoutType: 'single' },
  locale: 'en-us',
  headingStyles: [{ id: 'front', numbered: false }],
};

const table = (id: string, caption: string): Resource => ({
  id, typeId: 'table', kind: 'table', caption, createdAt: 0, updatedAt: 0,
  table: { model: { headerRowCount: 1, rows: [[{ content: 'Tide', isHeader: true }, { content: 'Height', isHeader: true }], [{ content: 'Spring' }, { content: '4.1 m' }]] } },
} as Resource);

const book = `# Contents {style="front" toc="false"}

:::toc

:::toc{of="table"}

# Tides

Heights in :ref{id="springs"} and :ref{id="neaps"}.`;

interface Elem { type: string; kids: Elem[]; contents?: string }

const textOf = (v: unknown): string | undefined => (v instanceof PDFHexString || v instanceof PDFString ? v.decodeText() : undefined);

function readElem(pdf: PDFDocument, ref: PDFRef): Elem {
  const dict = pdf.context.lookup(ref, PDFDict);
  const elem: Elem = { type: (dict.get(PDFName.of('S')) as PDFName).decodeText(), kids: [] };
  const k = dict.get(PDFName.of('K'));
  for (const kid of k instanceof PDFArray ? k.asArray() : k ? [k] : []) {
    if (kid instanceof PDFRef) elem.kids.push(readElem(pdf, kid));
    else if (kid instanceof PDFDict && (kid.get(PDFName.of('Type')) as PDFName | undefined)?.decodeText() === 'OBJR') {
      elem.contents = textOf(kid.lookup(PDFName.of('Obj'), PDFDict).get(PDFName.of('Contents')));
    }
  }
  return elem;
}

let root: Elem;

beforeAll(async () => {
  const resources = [table('springs', 'Spring tides at the harbour.'), table('neaps', 'Neap tides at the harbour.')];
  const doc = buildDocument({ markdown: book, resources, metadata: { title: 'Tides' } }, config);
  const bytes = await renderToPdf(doc, { fontProvider });
  const pdf = await PDFDocument.load(bytes);
  const treeRoot = pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
  root = readElem(pdf, (treeRoot.get(PDFName.of('K')) as PDFArray).get(0) as PDFRef);
}, 60_000);

describe('a list of tables in the tagged PDF (#1949)', () => {
  it('tags the contents and the list of tables as two TOCs', () => {
    const tocs = root.kids.filter((k) => k.type === 'TOC');
    expect(tocs).toHaveLength(2);
    const linkText = (item: Elem): string => item.kids.find((k) => k.type === 'Reference')!.kids.find((k) => k.type === 'Link')!.contents ?? '';
    expect(tocs[0]!.kids.map(linkText).map((t) => t.split(' ')[0])).toEqual(['Tides']);
    const rows = tocs[1]!.kids;
    expect(rows.every((k) => k.type === 'TOCI')).toBe(true);
    expect(rows.map(linkText).map((t) => t.replace(/\s+\S+$/, ''))).toEqual(['Spring tides at the harbour.', 'Neap tides at the harbour.']);
    // The table's number is the row's label.
    expect(rows[0]!.kids.map((k) => k.type)).toEqual(['Lbl', 'Reference']);
  });
});
