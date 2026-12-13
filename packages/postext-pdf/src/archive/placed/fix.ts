/**
 * What a placed PDF's own objects can have changed in place for PDF/A
 * (#1997), on the source document before its page is copied in:
 *
 * - DeviceRGB under a CMYK intent: a `DefaultRGB` (sRGB, ICC-based) in
 *   every resource dictionary its content is painted with, so the device
 *   colours are read as sRGB;
 * - LZW streams decoded and written again with Flate;
 * - transfer functions, halftones other than types 1 and 5, OPI,
 *   alternate pictures and interpolation taken out;
 * - in part 1, the optional content of its forms and pictures (each is
 *   shown).
 *
 * Part 1 transparency is settled with the rest of the file
 * (`settlePdfA1`), once every picture is in.
 */

import { PDFDict, PDFName, PDFNumber, PDFRawStream, PDFRef, PDFStream, decodePDFRawStream, type PDFDocument, type PDFObject } from 'pdf-lib';
import { srgbProfileBytes } from 'postext';
import { pdfNameOf as nameOf } from '../../print/pdfWalk.js';
import { lzwRewritable, reachableObjects, type PlacedPdfFinding } from './inspect.js';

const N = (s: string) => PDFName.of(s);

/** Change what `findings` say can be changed. */
export function fixPlacedPdf(doc: PDFDocument, findings: readonly PlacedPdfFinding[], part: 1 | 2 | 3 | 4): void {
  const ctx = doc.context;
  const lookup = (o: PDFObject | undefined): PDFObject | undefined => (o instanceof PDFRef ? ctx.lookup(o) : o);
  const has = (p: PlacedPdfFinding['problem']) => findings.some((f) => f.problem === p);
  const objects = reachableObjects(doc);

  if (has('deviceRgb')) {
    const profile = ctx.register(ctx.flateStream(srgbProfileBytes(), { N: 3 }));
    const defaultRgb = ctx.obj([N('ICCBased'), profile]);
    const dicts = new Set<PDFDict>();
    const page = doc.getPage(0);
    // The page's own resources, made its own (an inherited dictionary is
    // shared with other pages, which are not placed).
    const pageRes = page.node.Resources();
    if (pageRes) dicts.add(pageRes);
    for (const o of objects) {
      const d = o instanceof PDFStream ? o.dict : o instanceof PDFDict ? o : undefined;
      if (!d) continue;
      // Forms, tiling patterns and Type 3 fonts paint with resources of
      // their own.
      const res = lookup(d.get(N('Resources')));
      if (res instanceof PDFDict) dicts.add(res);
    }
    for (const res of dicts) {
      let spaces = lookup(res.get(N('ColorSpace')));
      if (!(spaces instanceof PDFDict)) {
        spaces = ctx.obj({});
        res.set(N('ColorSpace'), spaces);
      }
      const s = spaces as PDFDict;
      if (!s.has(N('DefaultRGB'))) s.set(N('DefaultRGB'), defaultRgb);
    }
  }

  for (const [ref, obj] of ctx.enumerateIndirectObjects()) {
    if (!objects.has(obj) || !(obj instanceof PDFStream)) continue;
    const d = obj.dict;
    if (has('lzw') && obj instanceof PDFRawStream && lzwRewritable(obj, lookup)) {
      const f = lookup(d.get(N('Filter')));
      const lzw = nameOf(f) === 'LZWDecode' || (f !== undefined && f.toString().includes('/LZWDecode'));
      if (lzw) {
        const data = decodePDFRawStream(obj).decode();
        const dict: Record<string, PDFObject> = {};
        for (const [key, value] of d.entries()) {
          const k = key.decodeText();
          if (k !== 'Filter' && k !== 'DecodeParms' && k !== 'Length') dict[k] = value;
        }
        ctx.assign(ref, ctx.flateStream(data, dict));
      }
    }
  }

  if (has('deviceControls') || (part === 1 && has('optionalContent'))) {
    for (const o of reachableObjects(doc)) {
      const d = o instanceof PDFStream ? o.dict : o instanceof PDFDict ? o : undefined;
      if (!d) continue;
      const sub = nameOf(lookup(d.get(N('Subtype'))));
      if (sub === 'Image' || sub === 'Form') {
        d.delete(N('OPI'));
        d.delete(N('Alternates'));
        if (lookup(d.get(N('Interpolate')))?.toString() === 'true') d.set(N('Interpolate'), ctx.obj(false));
        if (part === 1) d.delete(N('OC'));
        if (sub === 'Form') {
          d.delete(N('PS'));
          if (nameOf(lookup(d.get(N('Subtype2')))) === 'PS') d.delete(N('Subtype2'));
        }
      }
      d.delete(N('TR'));
      const tr2 = lookup(d.get(N('TR2')));
      if (tr2 && nameOf(tr2) !== 'Default') d.set(N('TR2'), N('Default'));
      const ht = lookup(d.get(N('HT')));
      if (ht && nameOf(ht) !== 'Default') {
        const htd = ht instanceof PDFStream ? ht.dict : ht instanceof PDFDict ? ht : undefined;
        const type = htd ? lookup(htd.get(N('HalftoneType'))) : undefined;
        const t = type instanceof PDFNumber ? type.asNumber() : 0;
        if ((t !== 1 && t !== 5) || htd?.get(N('HalftoneName')) !== undefined) d.delete(N('HT'));
      }
    }
  }
}
