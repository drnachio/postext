/**
 * The PDF 2.0 parts of a PDF/UA-2 structure tree (ISO 14289-2, #1995):
 *
 * - the structure namespaces (ISO 32000-2 §14.8.6): an element of a type
 *   PDF 2.0 defines is in the PDF 2.0 namespace, one PDF 2.0 dropped
 *   (`BlockQuote`, `Code`, `BibEntry`, `TOC`, `TOCI`, `Reference`) in the
 *   PDF 1.7 namespace, which ISO 14289-2 accepts as it is; the MathML
 *   namespace is declared beside them for the formulas' MathML;
 * - a formula's MathML as an associated file of its `Formula` element
 *   (`/AF`, `application/mathml+xml`, relationship `Supplement`);
 * - structure destinations (`/SD` of a go-to action): the element a link,
 *   an outline entry or a named destination lands on.
 */

import { PDFArray, PDFDict, PDFHexString, PDFName, PDFString, type PDFContext, type PDFDocument, type PDFObject, type PDFRef } from 'pdf-lib';

export const PDF2_NS = 'http://iso.org/pdf2/ssn';
export const PDF17_NS = 'http://iso.org/pdf/ssn';
export const MATHML_NS = 'http://www.w3.org/1998/Math/MathML';

/** The structure types of the PDF 2.0 namespace this backend writes. */
const PDF2_TYPES = new Set([
  'Document', 'DocumentFragment', 'Part', 'Sect', 'Div', 'Aside', 'NonStruct',
  'P', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'Title', 'FENote', 'Sub',
  'Lbl', 'Span', 'Em', 'Strong', 'Link', 'Annot', 'Form',
  'Ruby', 'RB', 'RT', 'RP', 'Warichu', 'WT', 'WP',
  'L', 'LI', 'LBody', 'Table', 'TR', 'TH', 'TD', 'THead', 'TBody', 'TFoot',
  'Caption', 'Figure', 'Formula',
]);

/** The namespace dictionaries of a file, registered once. */
export interface Pdf2Namespaces {
  pdf2: PDFRef;
  pdf17: PDFRef;
  mathml: PDFRef;
}

export function registerNamespaces(ctx: PDFContext): Pdf2Namespaces {
  const ns = (uri: string) => ctx.register(ctx.obj({ Type: PDFName.of('Namespace'), NS: PDFString.of(uri) }));
  return { pdf2: ns(PDF2_NS), pdf17: ns(PDF17_NS), mathml: ns(MATHML_NS) };
}

/** The namespace an element of `type` is in. */
export function namespaceOf(type: string, ns: Pdf2Namespaces): PDFRef {
  return PDF2_TYPES.has(type) ? ns.pdf2 : ns.pdf17;
}

/** The `/Namespaces` array of the tree root. */
export function namespacesArray(ctx: PDFContext, ns: Pdf2Namespaces): PDFArray {
  return ctx.obj([ns.pdf2, ns.pdf17, ns.mathml]);
}

/** The `/AF` array of a formula: its MathML as an embedded file. `n` names
 *  the file (`formula-3.mml`) so the files of one PDF read apart. */
export function mathmlAssociatedFile(ctx: PDFContext, mathml: string, n: number): PDFArray {
  const bytes = new TextEncoder().encode(mathml);
  const stream = ctx.register(ctx.flateStream(bytes, {
    Type: 'EmbeddedFile',
    Subtype: PDFName.of('application/mathml+xml'),
    Params: { Size: bytes.length },
  }));
  const name = `formula-${n}.mml`;
  const spec = ctx.register(ctx.obj({
    Type: 'Filespec',
    F: PDFString.of(name),
    UF: PDFHexString.fromText(name),
    Desc: PDFHexString.fromText('MathML of the formula'),
    AFRelationship: 'Supplement',
    EF: { F: stream, UF: stream },
  }));
  return ctx.obj([spec]);
}

/** List the formulas' MathML files in the `EmbeddedFiles` name tree
 *  (#1976): PDF/A-4f requires the tree in the catalog even when the book
 *  attaches nothing else. A tree already there keeps its entries. */
export function listEmbeddedFiles(pdfDoc: PDFDocument, files: ReadonlyArray<[string, PDFRef]>): void {
  if (files.length === 0) return;
  const ctx = pdfDoc.context;
  let names = pdfDoc.catalog.lookupMaybe(PDFName.of('Names'), PDFDict);
  if (!names) {
    names = ctx.obj({}) as PDFDict;
    pdfDoc.catalog.set(PDFName.of('Names'), names);
  }
  const old = names.lookupMaybe(PDFName.of('EmbeddedFiles'), PDFDict)?.lookupMaybe(PDFName.of('Names'), PDFArray)?.asArray() ?? [];
  const pairs: Array<[string, PDFObject]> = [];
  for (let i = 0; i + 1 < old.length; i += 2) {
    const key = old[i];
    pairs.push([key instanceof PDFHexString || key instanceof PDFString ? key.decodeText() : String(key), old[i + 1]!]);
  }
  pairs.push(...files);
  pairs.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  const tree = ctx.obj({ Names: ctx.obj(pairs.flatMap(([n, ref]) => [PDFHexString.fromText(n), ref])) });
  names.set(PDFName.of('EmbeddedFiles'), ctx.register(tree));
}

/** A go-to action to `dest` (an explicit destination) that also names the
 *  element it lands on (`/SD`, ISO 32000-2 §12.6.4.2): the same view, its
 *  first entry the element instead of the page. */
export function structGoTo(ctx: PDFContext, dest: PDFArray, elem: PDFRef): PDFDict {
  const view: PDFObject[] = dest.asArray().slice(1);
  return ctx.obj({ Type: PDFName.of('Action'), S: PDFName.of('GoTo'), D: dest, SD: ctx.obj([elem, ...view]) }) as PDFDict;
}
