/**
 * PDF/A-1 (#1994): what PDF 1.4 lacks, settled on the finished document
 * once its pictures and fonts are written (`pdfDoc.flush()`), before
 * saving. The pages set translucent colours over their paper while they
 * are painted (`withFlatTransparency`, or a print mode's own
 * flattening); this pass meets what is left:
 *
 * - a picture with a soft mask (a PNG's alpha, a rasterised SVG) is
 *   composited over the paper and its mask dropped;
 * - a graphics state's alpha (`ca`, `CA`) set to 1, its soft mask to
 *   `None` and its blend mode to `Normal`, an annotation's `CA` to 1;
 * - transparency groups (`/Group /S /Transparency`) dropped from pages and
 *   forms, the catalogue's optional content (`OCProperties`) too.
 *
 * With `fix: false` (`archive.onConflict: 'error'`) nothing is changed:
 * the report says what the file holds, and the render is refused.
 */

import { PDFArray, PDFDict, PDFName, PDFNumber, PDFRawStream, PDFRef, PDFStream, decodePDFRawStream, type PDFContext, type PDFDocument, type PDFObject } from 'pdf-lib';
import type { FlatScope } from './flatten.js';

/** What the pass met: pictures composited, and what it could only drop
 *  (it shows as opaque or unblended), by what it was. */
export interface PdfA1Report {
  /** Pictures composited over the paper. */
  pictures: number;
  /** Alpha states, soft masks, blend modes and groups set aside; a
   *  picture whose mask could not be composited (its data is not
   *  8-bit Flate, or its colours indexed) counts here. */
  dropped: number;
  /** One line per kind of thing met, for an error. */
  found: string[];
}

const N = (s: string) => PDFName.of(s);

/** A name object's text, or undefined. */
function nameOf(o: PDFObject | undefined): string | undefined {
  return o instanceof PDFName ? o.decodeText() : undefined;
}

function numberOf(o: PDFObject | undefined): number | undefined {
  return o instanceof PDFNumber ? o.asNumber() : undefined;
}

/** The colour components of an image's space and the value of the bare
 *  paper in them, or undefined for a space the pass does not composite
 *  (Indexed, Pattern, Lab). */
function paperComponents(context: PDFContext, cs: PDFObject | undefined, paper: FlatScope['paper']): number[] | undefined {
  const space = cs instanceof PDFRef ? context.lookup(cs) : cs;
  const gray = Math.round((0.299 * paper.r + 0.587 * paper.g + 0.114 * paper.b) * 255);
  const rgb = [paper.r, paper.g, paper.b].map((v) => Math.round(v * 255));
  const name = nameOf(space);
  if (name === 'DeviceRGB') return rgb;
  if (name === 'DeviceGray') return [gray];
  // Subtractive spaces: the paper is no ink.
  if (name === 'DeviceCMYK') return [0, 0, 0, 0];
  if (!(space instanceof PDFArray)) return undefined;
  const family = nameOf(space.get(0));
  if (family === 'ICCBased') {
    const profile = context.lookup(space.get(1));
    const n = profile instanceof PDFStream ? numberOf(profile.dict.get(N('N'))) : undefined;
    return n === 3 ? rgb : n === 1 ? [gray] : n === 4 ? [0, 0, 0, 0] : undefined;
  }
  if (family === 'Separation') return [0];
  if (family === 'DeviceN') {
    const names = context.lookup(space.get(1));
    return names instanceof PDFArray ? new Array<number>(names.size()).fill(0) : undefined;
  }
  return undefined;
}

/** The decoded samples of an 8-bit image stream, or undefined. */
function samples(stream: PDFStream): Uint8Array | undefined {
  if (!(stream instanceof PDFRawStream)) return undefined;
  if (numberOf(stream.dict.get(N('BitsPerComponent'))) !== 8) return undefined;
  const filter = stream.dict.get(N('Filter'));
  const filters = filter instanceof PDFArray ? filter.asArray().map(nameOf) : filter ? [nameOf(filter)] : [];
  if (filters.some((f) => f !== 'FlateDecode')) return undefined;
  if (stream.dict.get(N('DecodeParms'))) return undefined;
  // A Decode array other than the identity ([0 1 0 1 …]) inverts or
  // narrows the samples: left alone.
  const decode = stream.dict.get(N('Decode'));
  if (decode && !(decode instanceof PDFArray && decode.asArray().every((v, i) => numberOf(v) === i % 2))) return undefined;
  try {
    return decodePDFRawStream(stream).decode();
  } catch {
    return undefined;
  }
}

/** Composite an image over the paper by its soft mask; false when it
 *  cannot be (the mask is then only dropped). */
function compositeImage(context: PDFContext, ref: PDFRef, image: PDFStream, mask: PDFStream, paper: FlatScope['paper']): boolean {
  const d = image.dict;
  const w = numberOf(d.get(N('Width')));
  const h = numberOf(d.get(N('Height')));
  const mw = numberOf(mask.dict.get(N('Width')));
  const mh = numberOf(mask.dict.get(N('Height')));
  const ground = paperComponents(context, d.get(N('ColorSpace')), paper);
  if (!w || !h || !mw || !mh || !ground || mask.dict.get(N('Matte'))) return false;
  const px = samples(image);
  const alpha = samples(mask);
  const n = ground.length;
  if (!px || !alpha || px.length < w * h * n || alpha.length < mw * mh) return false;
  const out = new Uint8Array(w * h * n);
  for (let y = 0; y < h; y++) {
    const my = Math.min(mh - 1, Math.floor((y * mh) / h));
    for (let x = 0; x < w; x++) {
      const mx = Math.min(mw - 1, Math.floor((x * mw) / w));
      const a = alpha[my * mw + mx]! / 255;
      const at = (y * w + x) * n;
      for (let k = 0; k < n; k++) out[at + k] = Math.round(px[at + k]! * a + ground[k]! * (1 - a));
    }
  }
  const dict: Record<string, PDFObject> = {};
  for (const [key, value] of d.entries()) {
    const k = key.decodeText();
    if (k !== 'Filter' && k !== 'DecodeParms' && k !== 'Length' && k !== 'SMask') dict[k] = value;
  }
  context.assign(ref, context.flateStream(out, dict));
  return true;
}

/** Settle the file for PDF/A-1. `paper`: the colour pictures are set over
 *  (the book's page background, else white). */
export function settlePdfA1(pdfDoc: PDFDocument, paper: FlatScope['paper'], fix: boolean): PdfA1Report {
  const context = pdfDoc.context;
  const report: PdfA1Report = { pictures: 0, dropped: 0, found: [] };
  const found = new Set<string>();
  const masks = new Set<PDFRef>();

  // Pictures first: their masks are streams of their own.
  for (const [ref, obj] of context.enumerateIndirectObjects()) {
    if (!(obj instanceof PDFStream) || nameOf(obj.dict.get(N('Subtype'))) !== 'Image') continue;
    const d = obj.dict;
    if (nameOf(d.lookup(N('Filter')) as PDFObject | undefined) === 'JPXDecode') found.add('a JPEG 2000 picture');
    const maskRef = d.get(N('SMask'));
    if (!maskRef) continue;
    found.add('a picture with a soft mask (alpha)');
    if (!fix) continue;
    const mask = context.lookup(maskRef);
    if (mask instanceof PDFStream && compositeImage(context, ref, obj, mask, paper)) report.pictures++;
    else {
      d.delete(N('SMask'));
      report.dropped++;
    }
    if (maskRef instanceof PDFRef) masks.add(maskRef);
  }
  for (const m of masks) context.delete(m);

  /** One dictionary: a graphics state, an annotation, a page or a form. */
  const settle = (dict: PDFDict): void => {
    const type = nameOf(dict.get(N('Type')));
    const sub = nameOf(dict.get(N('Subtype')));
    if (sub === 'Image') return;
    for (const key of ['ca', 'CA']) {
      const v = numberOf(dict.get(N(key)));
      if (v === undefined || v >= 1) continue;
      found.add(type === 'Annot' ? 'a translucent annotation' : 'a translucent paint (alpha)');
      if (fix) {
        dict.set(N(key), PDFNumber.of(1));
        report.dropped++;
      }
    }
    const bm = dict.get(N('BM'));
    const bmName = bm instanceof PDFArray ? nameOf(bm.get(0)) : nameOf(bm);
    if (bm && bmName !== 'Normal' && bmName !== 'Compatible') {
      found.add('a blend mode');
      if (fix) {
        dict.set(N('BM'), N('Normal'));
        report.dropped++;
      }
    }
    const smask = dict.get(N('SMask'));
    if (smask && nameOf(smask) !== 'None') {
      found.add('a soft mask');
      if (fix) {
        dict.set(N('SMask'), N('None'));
        report.dropped++;
      }
    }
    const group = dict.lookup(N('Group'));
    if (group instanceof PDFDict && nameOf(group.get(N('S'))) === 'Transparency') {
      // A group over opaque paint changes nothing once the paint inside is
      // flattened; not counted.
      if (fix) dict.delete(N('Group'));
      else found.add('a transparency group');
    }
  };
  /** Every dictionary held directly in `obj` (not through a reference). */
  const visit = (obj: PDFObject, depth: number): void => {
    if (depth > 32) return;
    if (obj instanceof PDFStream) visit(obj.dict, depth + 1);
    else if (obj instanceof PDFDict) {
      settle(obj);
      for (const [, v] of obj.entries()) visit(v, depth + 1);
    } else if (obj instanceof PDFArray) for (const v of obj.asArray()) visit(v, depth + 1);
  };
  for (const [, obj] of context.enumerateIndirectObjects()) visit(obj, 0);
  // Pages are dictionaries of the tree, met above; the catalogue too.
  if (pdfDoc.catalog.has(N('OCProperties'))) {
    found.add('optional content (layers)');
    if (fix) pdfDoc.catalog.delete(N('OCProperties'));
  }
  report.found = [...found];
  return report;
}
