/**
 * What a conformant PDF holds, read back from its bytes (#1996): the
 * identification its XMP packet declares (PDF/A part and level, PDF/UA
 * part, PDF/X version), the packet itself, the associated files with
 * their relationship and size, the structure tree in a few counts, and the
 * facts a handful of catalog-level rules of PDF/A and PDF/UA look at
 * (an output intent, embedded fonts, a language, a title shown in the
 * window bar). It is not a validator: veraPDF is (`postext pdf --validate`).
 *
 * Read only: the file is not changed, and nothing here writes it.
 */

import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFNumber, PDFRawStream, PDFRef, PDFStream, PDFString, decodePDFRawStream, type PDFObject } from 'pdf-lib';

export interface PdfArchiveAttachment {
  name: string;
  /** Bytes, from the embedded file's `Params /Size`. */
  size?: number;
  /** `Source`, `Data`, `Supplement`… (`AFRelationship`). */
  relationship?: string;
  /** MIME type (the embedded file's `Subtype`). */
  mimeType?: string;
  description?: string;
}

export interface PdfArchiveReport {
  /** `1.4`, `1.7`, `2.0`… from the header. */
  version: string;
  /** `pdfaid:part` and `pdfaid:conformance` (`B`, `U`, `A`; absent for
   *  plain part 4). */
  pdfa?: { part: number; conformance?: string };
  /** `pdfuaid:part`. */
  pdfua?: number;
  /** `pdfxid:GTS_PDFXVersion`, else the Info dictionary's. */
  pdfx?: string;
  /** The XMP packet, as written. */
  xmp?: string;
  /** An output intent `GTS_PDFA1` with its profile embedded. */
  pdfaOutputIntent: boolean;
  attachments: PdfArchiveAttachment[];
  /** Fonts by name whose font program is not in the file. */
  fontsNotEmbedded: string[];
  /** The catalog's `/Lang`. */
  lang?: string;
  /** The Info or XMP title is set, and `DisplayDocTitle` is true. */
  title?: string;
  displayDocTitle: boolean;
  /** `MarkInfo /Marked true`. */
  marked: boolean;
  /** The structure tree in counts, when the file has one. */
  structure?: {
    elements: number;
    /** Elements by standard type (custom roles through the RoleMap). */
    roles: Record<string, number>;
    figures: number;
    /** Figures with alternative text (`/Alt`). */
    figuresWithAlt: number;
  };
  encrypted: boolean;
}

const textOf = (o: PDFObject | undefined): string | undefined =>
  o instanceof PDFString || o instanceof PDFHexString ? o.decodeText() : o instanceof PDFName ? o.decodeText() : undefined;

const xmpValue = (xmp: string, key: string): string | undefined =>
  new RegExp(`${key}(?:>\\s*|\\s*=\\s*")([^<"]+)`).exec(xmp)?.[1]?.trim();

/** Read a PDF back for its conformance report. */
export async function readArchiveReport(bytes: Uint8Array): Promise<PdfArchiveReport> {
  const header = new TextDecoder('latin1').decode(bytes.subarray(0, 16));
  const version = /%PDF-(\d\.\d)/.exec(header)?.[1] ?? '?';
  const pdf = await PDFDocument.load(bytes, { ignoreEncryption: true, updateMetadata: false });
  const ctx = pdf.context;
  const lookup = (o: PDFObject | undefined): PDFObject | undefined => (o instanceof PDFRef ? ctx.lookup(o) : o);
  const dictOf = (o: PDFObject | undefined): PDFDict | undefined => {
    const v = lookup(o);
    return v instanceof PDFDict ? v : undefined;
  };
  const cat = pdf.catalog;
  const get = (d: PDFDict | undefined, key: string) => lookup(d?.get(PDFName.of(key)));

  let xmp: string | undefined;
  const meta = get(cat, 'Metadata');
  if (meta instanceof PDFRawStream) xmp = new TextDecoder().decode(decodePDFRawStream(meta).decode());
  const part = xmp ? xmpValue(xmp, 'pdfaid:part') : undefined;
  const level = xmp ? xmpValue(xmp, 'pdfaid:conformance') : undefined;
  const uaPart = xmp ? xmpValue(xmp, 'pdfuaid:part') : undefined;
  const info = dictOf(ctx.trailerInfo.Info);
  const pdfx = (xmp ? xmpValue(xmp, 'pdfxid:GTS_PDFXVersion') : undefined) ?? textOf(get(info, 'GTS_PDFXVersion'));

  const intents = get(cat, 'OutputIntents');
  const pdfaOutputIntent = intents instanceof PDFArray && intents.asArray().some((r) => {
    const d = dictOf(r);
    return textOf(get(d, 'S')) === 'GTS_PDFA1' && get(d, 'DestOutputProfile') instanceof PDFStream;
  });

  // Associated files: the catalog's /AF, else the EmbeddedFiles tree.
  const specs: PDFDict[] = [];
  const af = get(cat, 'AF');
  if (af instanceof PDFArray) for (const r of af.asArray()) { const d = dictOf(r); if (d) specs.push(d); }
  if (specs.length === 0) {
    const walk = (node: PDFDict | undefined, depth: number) => {
      if (!node || depth > 32) return;
      const names = get(node, 'Names');
      if (names instanceof PDFArray) for (let i = 1; i < names.size(); i += 2) { const d = dictOf(names.get(i)); if (d) specs.push(d); }
      const kids = get(node, 'Kids');
      if (kids instanceof PDFArray) for (const k of kids.asArray()) walk(dictOf(k), depth + 1);
    };
    walk(dictOf(get(dictOf(get(cat, 'Names')), 'EmbeddedFiles')), 0);
  }
  const attachments = specs.map((spec): PdfArchiveAttachment => {
    const file = lookup(dictOf(get(spec, 'EF'))?.get(PDFName.of('F')));
    const fileDict = file instanceof PDFStream ? file.dict : undefined;
    const size = get(dictOf(get(fileDict, 'Params')), 'Size');
    const out: PdfArchiveAttachment = { name: textOf(get(spec, 'UF')) ?? textOf(get(spec, 'F')) ?? '?' };
    if (size instanceof PDFNumber) out.size = size.asNumber();
    const rel = textOf(get(spec, 'AFRelationship'));
    if (rel) out.relationship = rel;
    const mime = textOf(get(fileDict, 'Subtype'));
    if (mime) out.mimeType = mime;
    const desc = textOf(get(spec, 'Desc'));
    if (desc) out.description = desc;
    return out;
  });

  // Fonts whose program is not in the file (Type 3 draws its glyphs, a
  // composite font's program is its descendant's).
  const fontsNotEmbedded = new Set<string>();
  for (const [, obj] of ctx.enumerateIndirectObjects()) {
    if (!(obj instanceof PDFDict) || textOf(get(obj, 'Type')) !== 'Font') continue;
    const subtype = textOf(get(obj, 'Subtype'));
    if (subtype === 'Type0' || subtype === 'Type3') continue;
    const fd = dictOf(get(obj, 'FontDescriptor'));
    const embedded = !!fd && ['FontFile', 'FontFile2', 'FontFile3'].some((k) => get(fd, k) instanceof PDFStream);
    if (!embedded) fontsNotEmbedded.add((textOf(get(obj, 'BaseFont')) ?? '?').replace(/^[A-Z]{6}\+/, ''));
  }

  const markInfo = dictOf(get(cat, 'MarkInfo'));
  const prefs = dictOf(get(cat, 'ViewerPreferences'));
  const title = textOf(get(info, 'Title')) ?? (xmp ? /<dc:title>[\s\S]*?<rdf:li[^>]*>([^<]*)</.exec(xmp)?.[1] : undefined);
  const report: PdfArchiveReport = {
    version,
    pdfaOutputIntent,
    attachments,
    fontsNotEmbedded: [...fontsNotEmbedded],
    displayDocTitle: get(prefs, 'DisplayDocTitle')?.toString() === 'true',
    marked: get(markInfo, 'Marked')?.toString() === 'true',
    encrypted: ctx.trailerInfo.Encrypt !== undefined,
  };
  if (part && /^\d+$/.test(part)) report.pdfa = { part: Number(part), ...(level ? { conformance: level } : {}) };
  if (uaPart && /^\d+$/.test(uaPart)) report.pdfua = Number(uaPart);
  if (pdfx) report.pdfx = pdfx;
  if (xmp) report.xmp = xmp;
  const lang = textOf(get(cat, 'Lang'));
  if (lang) report.lang = lang;
  if (title?.trim()) report.title = title.trim();

  const root = dictOf(get(cat, 'StructTreeRoot'));
  if (root) {
    const roleMap = dictOf(get(root, 'RoleMap'));
    const standard = (role: string): string => {
      let r = role;
      for (let i = 0; i < 8; i++) {
        const next = textOf(get(roleMap, r));
        if (!next || next === r) break;
        r = next;
      }
      return r;
    };
    const structure = { elements: 0, roles: {} as Record<string, number>, figures: 0, figuresWithAlt: 0 };
    const seen = new Set<PDFDict>();
    const stack: PDFObject[] = [root.get(PDFName.of('K'))].filter((k): k is PDFObject => k !== undefined);
    while (stack.length > 0) {
      const node = lookup(stack.pop());
      if (node instanceof PDFArray) { stack.push(...node.asArray()); continue; }
      if (!(node instanceof PDFDict) || seen.has(node)) continue;
      seen.add(node);
      const s = textOf(get(node, 'S'));
      if (!s) continue;
      const role = standard(s);
      structure.elements++;
      structure.roles[role] = (structure.roles[role] ?? 0) + 1;
      if (role === 'Figure') {
        structure.figures++;
        if (textOf(get(node, 'Alt'))?.trim()) structure.figuresWithAlt++;
      }
      const k = node.get(PDFName.of('K'));
      if (k !== undefined) stack.push(k);
    }
    report.structure = structure;
  }
  return report;
}
