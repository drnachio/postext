/**
 * What a placed PDF (a figure's PDF, or an SVG's print master) brings into
 * a PDF/A file (#1997). The first page is copied in as a form XObject with
 * everything its resources reach: its fonts, colour spaces, pictures,
 * graphics states and inner forms. Its annotations, actions and scripts
 * stay behind (a form XObject has none), so they are noted, not broken.
 *
 * Read only: `fixPlacedPdf` changes what can be changed in place.
 */

import { PDFArray, PDFDict, PDFName, PDFNumber, PDFRawStream, PDFRef, PDFStream, type PDFDocument, type PDFObject, type PDFPage } from 'pdf-lib';
import { pdfNameOf as nameOf, pdfWalk } from '../../print/pdfWalk.js';

/** What a placed PDF holds that a PDF/A part forbids, or leaves behind. */
export type PlacedPdfProblem =
  /** A font used without its font program. */
  | 'fontNotEmbedded'
  /** DeviceRGB paint under a CMYK output intent. */
  | 'deviceRgb'
  /** DeviceCMYK paint under an RGB output intent. */
  | 'deviceCmyk'
  /** Alpha, soft masks, blend modes or transparency groups (part 1). */
  | 'transparency'
  /** A JPEG 2000 picture (part 1 is PDF 1.4). */
  | 'jpx'
  /** A stream compressed with LZW. */
  | 'lzw'
  /** Optional content (layers) on a form or picture (part 1). */
  | 'optionalContent'
  /** Transfer functions, halftones, OPI, alternate or interpolated
   *  pictures: device controls PDF/A forbids. */
  | 'deviceControls'
  /** A PostScript XObject or a form carrying PostScript. */
  | 'postscript'
  /** The file is encrypted: its streams cannot be read here. */
  | 'encrypted'
  /** Actions or JavaScript on its page, its annotations or its catalog,
   *  which a placed page does not carry. */
  | 'interactive';

export interface PlacedPdfFinding {
  problem: PlacedPdfProblem;
  /** Font names, for `fontNotEmbedded`. */
  names?: string[];
  /** It can be changed in place (`fixPlacedPdf`); else the picture is
   *  drawn some other way. `interactive` is neither: it is left out. */
  fixable: boolean;
}

/** The target a placed PDF is checked against. */
export interface PlacedPdfRules {
  part: 1 | 2 | 3 | 4;
  /** The colour family of the file's output intent. */
  intent: 'rgb' | 'cmyk';
}

/** Every object the page's content and resources reach: what goes into
 *  the file with the placed page. */
export function reachableObjects(doc: PDFDocument): Set<PDFObject> {
  const page = doc.getPage(0);
  const out = new Set<PDFObject>();
  const stack: PDFObject[] = [];
  const res = page.node.Resources();
  if (res) stack.push(res);
  const contents = page.node.get(PDFName.of('Contents'));
  if (contents) stack.push(contents);
  while (stack.length > 0) {
    let o = stack.pop()!;
    if (o instanceof PDFRef) o = doc.context.lookup(o) as PDFObject;
    if (!o || out.has(o)) continue;
    out.add(o);
    const dict = o instanceof PDFStream ? o.dict : o instanceof PDFDict ? o : undefined;
    if (dict) {
      for (const [k, v] of dict.entries()) {
        // Up the page tree, or into the structure tree: not copied.
        const key = k.decodeText();
        if (key !== 'Parent' && key !== 'P' && key !== 'StructParent' && key !== 'StructParents') stack.push(v);
      }
    } else if (o instanceof PDFArray) for (const v of o.asArray()) stack.push(v);
  }
  return out;
}

const filtersOf = (d: PDFDict, lookup: (o: PDFObject | undefined) => PDFObject | undefined): string[] => {
  const f = lookup(d.get(PDFName.of('Filter')));
  return f instanceof PDFArray ? f.asArray().map((x) => nameOf(lookup(x)) ?? '') : f ? [nameOf(f) ?? ''] : [];
};

/** The filters pdf-lib decodes, so an LZW stream can be written again. */
const DECODABLE = new Set(['FlateDecode', 'LZWDecode', 'ASCIIHexDecode', 'ASCII85Decode', 'RunLengthDecode']);

/** Whether an LZW stream can be decoded and written with Flate. */
export function lzwRewritable(s: PDFStream, lookup: (o: PDFObject | undefined) => PDFObject | undefined): boolean {
  return s instanceof PDFRawStream && !s.dict.get(PDFName.of('DecodeParms')) && filtersOf(s.dict, lookup).every((f) => DECODABLE.has(f));
}

/** Check the first page of a placed PDF against a PDF/A part. */
export function inspectPlacedPdf(doc: PDFDocument, rules: PlacedPdfRules): PlacedPdfFinding[] {
  const lookup = (o: PDFObject | undefined): PDFObject | undefined => (o instanceof PDFRef ? doc.context.lookup(o) : o);
  const found = new Map<PlacedPdfProblem, PlacedPdfFinding>();
  const note = (problem: PlacedPdfProblem, fixable: boolean, name?: string): void => {
    const f = found.get(problem) ?? { problem, fixable: true };
    // One unfixable case makes the whole problem so.
    f.fixable = f.fixable && fixable;
    if (name) f.names = [...new Set([...(f.names ?? []), name])].sort();
    found.set(problem, f);
  };
  if (doc.isEncrypted) {
    note('encrypted', false);
    return [...found.values()];
  }

  const embedded = (font: PDFDict): boolean => {
    const sub = nameOf(lookup(font.get(PDFName.of('Subtype'))));
    if (sub === 'Type3') return true;
    if (sub === 'Type0') {
      const kids = lookup(font.get(PDFName.of('DescendantFonts')));
      const kid = kids instanceof PDFArray ? lookup(kids.get(0)) : undefined;
      return kid instanceof PDFDict ? embedded(kid) : false;
    }
    const fd = lookup(font.get(PDFName.of('FontDescriptor')));
    return fd instanceof PDFDict && ['FontFile', 'FontFile2', 'FontFile3'].some((k) => fd.get(PDFName.of(k)) !== undefined);
  };
  const device = (n: string | undefined): void => {
    if ((n === 'DeviceRGB' || n === 'RGB') && rules.intent === 'cmyk') note('deviceRgb', true);
    if ((n === 'DeviceCMYK' || n === 'CMYK') && rules.intent === 'rgb') note('deviceCmyk', false);
  };
  const space = (cs: PDFObject | undefined): void => {
    const v = lookup(cs);
    device(nameOf(v));
    if (!(v instanceof PDFArray)) return;
    const kind = nameOf(lookup(v.get(0)));
    if (kind === 'Indexed') space(v.get(1));
    if (kind === 'Separation' || kind === 'DeviceN') space(v.get(2));
    if (kind === 'Pattern' && v.size() > 1) space(v.get(1));
  };
  const walk = pdfWalk(doc.context, {
    font: (font) => {
      if (!embedded(font)) note('fontNotEmbedded', false, nameOf(lookup(font.get(PDFName.of('BaseFont')))) ?? 'unnamed');
    },
    space,
    content: (text) => {
      if (rules.intent === 'cmyk' && /(^|[\s\]])(rg|RG)(?=\s|$)/.test(text)) note('deviceRgb', true);
      if (rules.intent === 'rgb' && /(^|[\s\]])(k|K)(?=\s|$)/.test(text)) note('deviceCmyk', false);
    },
  });
  // What the form XObject gets: the page's content and resources, not
  // its group or its annotations' appearances.
  const page = doc.getPage(0);
  const res = page.node.Resources();
  const contents = page.node.get(PDFName.of('Contents'));
  walk.page({ node: { Resources: () => res, get: (k: PDFName) => (k === PDFName.of('Contents') ? contents : undefined), lookup: () => undefined } } as unknown as PDFPage);
  if (rules.part === 1 && walk.transparency) note('transparency', true);

  for (const o of reachableObjects(doc)) {
    const d = o instanceof PDFStream ? o.dict : o instanceof PDFDict ? o : undefined;
    if (!d) continue;
    const sub = nameOf(lookup(d.get(PDFName.of('Subtype'))));
    if (o instanceof PDFStream) {
      const filters = filtersOf(d, lookup);
      if (filters.includes('LZWDecode')) note('lzw', lzwRewritable(o, lookup));
      if (sub === 'Image' && filters.includes('JPXDecode') && rules.part === 1) note('jpx', false);
      if (sub === 'PS' || d.get(PDFName.of('PS')) !== undefined || nameOf(lookup(d.get(PDFName.of('Subtype2')))) === 'PS') {
        // A PostScript XObject is drawn by name: it cannot be taken out.
        note('postscript', sub !== 'PS');
      }
    }
    if (sub === 'Image' || sub === 'Form') {
      if (d.get(PDFName.of('OPI')) !== undefined || d.get(PDFName.of('Alternates')) !== undefined) note('deviceControls', true);
      if (lookup(d.get(PDFName.of('Interpolate')))?.toString() === 'true') note('deviceControls', true);
      if (rules.part === 1 && d.get(PDFName.of('OC')) !== undefined) note('optionalContent', true);
    }
    // A graphics state's device controls.
    if (d.get(PDFName.of('TR')) !== undefined) note('deviceControls', true);
    const tr2 = lookup(d.get(PDFName.of('TR2')));
    if (tr2 && nameOf(tr2) !== 'Default') note('deviceControls', true);
    const ht = lookup(d.get(PDFName.of('HT')));
    if (ht && nameOf(ht) !== 'Default') {
      const htd = ht instanceof PDFStream ? ht.dict : ht instanceof PDFDict ? ht : undefined;
      const type = htd ? lookup(htd.get(PDFName.of('HalftoneType'))) : undefined;
      const t = type instanceof PDFNumber ? type.asNumber() : 0;
      if ((t !== 1 && t !== 5) || htd?.get(PDFName.of('HalftoneName')) !== undefined) note('deviceControls', true);
    }
  }

  // What stays behind: the actions and scripts of its page, its
  // annotations and its catalog (a plain link is left out as always, and
  // not noted).
  const annots = lookup(page.node.get(PDFName.of('Annots')));
  const names = lookup(doc.catalog.get(PDFName.of('Names')));
  const scripted = (a: PDFObject | undefined): boolean => {
    const d = lookup(a);
    if (!(d instanceof PDFDict)) return false;
    if (d.get(PDFName.of('AA')) !== undefined) return true;
    const action = lookup(d.get(PDFName.of('A')));
    const kind = action instanceof PDFDict ? nameOf(lookup(action.get(PDFName.of('S')))) : undefined;
    return kind === 'JavaScript' || kind === 'Launch';
  };
  if (
    (annots instanceof PDFArray && annots.asArray().some(scripted))
    || page.node.get(PDFName.of('AA')) !== undefined
    || doc.catalog.get(PDFName.of('OpenAction')) !== undefined
    || doc.catalog.get(PDFName.of('AA')) !== undefined
    || (names instanceof PDFDict && names.get(PDFName.of('JavaScript')) !== undefined)
  ) note('interactive', true);
  return [...found.values()];
}

/** A finding in words, for the warning and the error. */
export function placedPdfFindingText(f: PlacedPdfFinding): string {
  switch (f.problem) {
    case 'fontNotEmbedded': return `font${(f.names?.length ?? 0) > 1 ? 's' : ''} not embedded (${(f.names ?? []).join(', ')})`;
    case 'deviceRgb': return 'DeviceRGB colour under a CMYK output intent';
    case 'deviceCmyk': return 'DeviceCMYK colour under an RGB output intent';
    case 'transparency': return 'transparency (PDF/A-1 has none)';
    case 'jpx': return 'a JPEG 2000 picture (PDF/A-1 is PDF 1.4)';
    case 'lzw': return 'LZW-compressed streams';
    case 'optionalContent': return 'optional content (PDF/A-1 has no layers)';
    case 'deviceControls': return 'transfer functions, halftones, OPI or interpolated pictures';
    case 'postscript': return 'PostScript';
    case 'encrypted': return 'encryption';
    case 'interactive': return 'actions or scripts';
  }
}
