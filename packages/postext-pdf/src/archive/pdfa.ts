/**
 * PDF/A (ISO 19005) and the metadata every conformance target shares
 * (#1962). Called once the pages, the structure tree, the forms and any
 * PDF/X parts are written, before saving:
 *
 * - the Info dictionary and one XMP packet that agree (`pdfaid`,
 *   `pdfuaid`, `pdfxid`, Dublin Core);
 * - the output intent `GTS_PDFA1`: sRGB for a screen file, the print
 *   profile of a CMYK one (shared with `GTS_PDFX` in a combined file);
 * - the trailer `/ID`;
 * - every annotation printable, no form scripts and no
 *   `NeedAppearances` (each widget carries its own appearance);
 * - attachments as associated files (`/AF`, `AFRelationship`) where the
 *   part takes them (3, 4f).
 */

import { PDFArray, PDFDict, PDFHexString, PDFName, PDFNumber, PDFRef, PDFString, type PDFDocument } from 'pdf-lib';
import { srgbProfileBytes, pdfAAllowsAttachments, type PdfConformanceTargets, type TdmReservation } from 'postext';
import type { PrintColorMode } from '../print/colorMode.js';
import { listEmbeddedFiles } from '../pdf-backend/structure/pdf2.js';
import { seededBytes } from '../print/pdfx.js';
import { buildXmp, xmpDate, type XmpPrism } from './xmp.js';
import { setXmpPacket } from './tdm.js';

/** A file the PDF carries as an associated file. */
export interface PdfAttachment {
  /** The file's name in the PDF (`chapter-01.md`). */
  name: string;
  bytes: Uint8Array;
  /** Its media type (`text/markdown`, `application/json`, `text/csv`). */
  mimeType: string;
  /** How it relates to the document: `Source` (what the PDF is made
   *  from), `Data` (the figures' and tables' data), `Supplement`,
   *  `Alternative`, `Unspecified`. */
  relationship: 'Source' | 'Data' | 'Supplement' | 'Alternative' | 'Unspecified';
  description?: string;
}

/** The metadata a conformant file writes. */
export interface ArchiveMeta {
  title: string;
  authors?: string[];
  lang?: string;
  description?: string;
  keywords?: string[];
  publisher?: string;
  rights?: string;
  identifier?: string;
  /** A journal article's PRISM fields (#1964). */
  prism?: XmpPrism;
  /** `xmpRights:WebStatement`: the licence's address. */
  webStatement?: string;
  /** W3C TDMRep (#2413): the text-and-data-mining reservation. */
  tdm?: TdmReservation;
}

/** What the writer changed to meet the targets, for the warnings. */
export interface ConformanceFixes {
  /** Form fields whose format or calculation scripts were dropped. */
  formScripts: number;
  /** Attachments left out: the part takes none. */
  attachmentsSkipped: string[];
  /** Annotations made printable. */
  annotationsPrinted: number;
}

export interface ConformanceOptions {
  targets: PdfConformanceTargets;
  /** The file is tagged (a structure tree): it declares PDF/UA-1. */
  tagged: boolean;
  meta: ArchiveMeta;
  /** `RenderToPdfOptions.date`; else now. */
  date?: Date;
  pages: number;
  /** The print mode of a CMYK render: its profile is the output intent. */
  printMode?: PrintColorMode;
  /** The PDF/X version string when `writePdfX` ran. */
  pdfx?: string;
  attachments?: readonly PdfAttachment[];
}

function hex(bytes: Uint8Array): string {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

function uuid(bytes: Uint8Array): string {
  const h = hex(bytes.subarray(0, 16));
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20, 32)}`;
}

/** The date to the second: XMP and the Info dictionary must agree. */
function toSecond(d: Date): Date {
  return new Date(Math.floor(d.getTime() / 1000) * 1000);
}

/** The output intents: `GTS_PDFA1` next to a `GTS_PDFX` one (the same
 *  profile), else of its own. */
function writeOutputIntent(pdfDoc: PDFDocument, printMode: PrintColorMode | undefined): void {
  const context = pdfDoc.context;
  const intents = pdfDoc.catalog.lookupMaybe(PDFName.of('OutputIntents'), PDFArray);
  const pdfxIntent = intents?.asArray().map((r) => context.lookup(r)).find((d): d is PDFDict => d instanceof PDFDict && d.get(PDFName.of('S'))?.toString() === '/GTS_PDFX');
  let intent: PDFDict;
  if (pdfxIntent) {
    intent = context.obj({}) as PDFDict;
    for (const [k, v] of pdfxIntent.entries()) intent.set(k, v);
    intent.set(PDFName.of('S'), PDFName.of('GTS_PDFA1'));
  } else if (printMode) {
    const profileRef = context.register(context.flateStream(printMode.profile.bytes, { N: 4 }));
    intent = context.obj({
      Type: 'OutputIntent', S: 'GTS_PDFA1',
      OutputConditionIdentifier: PDFString.of(printMode.condition.registryName),
      ...(printMode.condition.registryName !== 'Custom' ? { RegistryName: PDFString.of('http://www.color.org') } : {}),
      OutputCondition: PDFString.of(printMode.condition.condition),
      Info: PDFString.of(printMode.condition.name),
      DestOutputProfile: profileRef,
    }) as PDFDict;
  } else {
    const profileRef = context.register(context.flateStream(srgbProfileBytes(), { N: 3 }));
    intent = context.obj({
      Type: 'OutputIntent', S: 'GTS_PDFA1',
      OutputConditionIdentifier: PDFString.of('sRGB IEC61966-2.1'),
      RegistryName: PDFString.of('http://www.color.org'),
      Info: PDFString.of('sRGB IEC61966-2.1'),
      DestOutputProfile: profileRef,
    }) as PDFDict;
  }
  const list = intents ?? context.obj([]);
  list.push(context.register(intent));
  if (!intents) pdfDoc.catalog.set(PDFName.of('OutputIntents'), list);
}

/** Keep annotations printable (6.3.2) with only their normal appearance (6.3.3). */
function printAnnotations(pdfDoc: PDFDocument): number {
  let n = 0;
  for (const page of pdfDoc.getPages()) {
    const annots = page.node.lookupMaybe(PDFName.of('Annots'), PDFArray);
    for (const ref of annots?.asArray() ?? []) {
      const annot = pdfDoc.context.lookup(ref);
      if (!(annot instanceof PDFDict)) continue;
      // A checkbox's /N dictionary holds both its on and off states.
      // Keep that entire dictionary while removing press and hover effects.
      const appearance = annot.lookupMaybe(PDFName.of('AP'), PDFDict);
      appearance?.delete(PDFName.of('D'));
      appearance?.delete(PDFName.of('R'));
      const f = annot.lookupMaybe(PDFName.of('F'), PDFNumber)?.asNumber() ?? 0;
      // Print on; Invisible, Hidden, NoView and ToggleNoView off.
      const next = (f | 4) & ~(1 | 2 | 32 | 256);
      if (next !== f) {
        annot.set(PDFName.of('F'), PDFNumber.of(next));
        n++;
      }
    }
  }
  return n;
}

/** Drop the form fields' scripts and `NeedAppearances`. */
function dropFormScripts(pdfDoc: PDFDocument): number {
  const acro = pdfDoc.catalog.lookupMaybe(PDFName.of('AcroForm'), PDFDict);
  if (!acro) return 0;
  acro.delete(PDFName.of('NeedAppearances'));
  acro.delete(PDFName.of('CO'));
  let n = 0;
  const visit = (ref: unknown): void => {
    const field = ref instanceof PDFRef ? pdfDoc.context.lookup(ref) : ref;
    if (!(field instanceof PDFDict)) return;
    if (field.has(PDFName.of('AA'))) {
      field.delete(PDFName.of('AA'));
      n++;
    }
    for (const kid of field.lookupMaybe(PDFName.of('Kids'), PDFArray)?.asArray() ?? []) visit(kid);
  };
  for (const f of acro.lookupMaybe(PDFName.of('Fields'), PDFArray)?.asArray() ?? []) visit(f);
  return n;
}

/** Attach files as associated files of the document (`/AF`) and list
 *  them in the `EmbeddedFiles` name tree. */
function attachFiles(pdfDoc: PDFDocument, files: readonly PdfAttachment[], date: Date): void {
  const context = pdfDoc.context;
  const af = context.obj([]);
  const names: [string, PDFRef][] = [];
  for (const file of files) {
    const stream = context.flateStream(file.bytes, {
      Type: 'EmbeddedFile',
      Subtype: PDFName.of(file.mimeType),
      Params: { Size: file.bytes.length, ModDate: PDFString.fromDate(date) },
    });
    const streamRef = context.register(stream);
    const spec = context.register(context.obj({
      Type: 'Filespec',
      F: PDFString.of(file.name),
      UF: PDFHexString.fromText(file.name),
      ...(file.description ? { Desc: PDFHexString.fromText(file.description) } : {}),
      AFRelationship: file.relationship,
      EF: { F: streamRef, UF: streamRef },
    }));
    af.push(spec);
    names.push([file.name, spec]);
  }
  // Merged into a tree already written (a formula's MathML files, #1976).
  listEmbeddedFiles(pdfDoc, names);
  pdfDoc.catalog.set(PDFName.of('AF'), af);
}

/** Write what the targets declare. Returns what it changed. */
export function writeConformance(pdfDoc: PDFDocument, opts: ConformanceOptions): ConformanceFixes {
  const { targets } = opts;
  const pdfa = targets.pdfa;
  const fixes: ConformanceFixes = { formScripts: 0, attachmentsSkipped: [], annotationsPrinted: 0 };
  const context = pdfDoc.context;
  const date = toSecond(opts.date ?? new Date());
  const meta = opts.meta;

  // Trailer ID: kept from PDF/X, else made (from the date when one is given).
  const existing = context.trailerInfo.ID;
  let idBytes: Uint8Array;
  if (existing instanceof PDFArray && existing.get(0) instanceof PDFHexString) {
    idBytes = (existing.get(0) as PDFHexString).asBytes();
  } else {
    idBytes = opts.date
      ? seededBytes(`${xmpDate(date)}\n${meta.title}\n${opts.pages}`)
      : seededBytes(`${Date.now()}\n${Math.random()}\n${meta.title}`);
    const id = PDFHexString.of(hex(idBytes));
    context.trailerInfo.ID = context.obj([id, id]);
  }

  if (pdfa) {
    writeOutputIntent(pdfDoc, opts.printMode);
    fixes.annotationsPrinted = printAnnotations(pdfDoc);
    fixes.formScripts = dropFormScripts(pdfDoc);
    if (opts.attachments?.length) {
      if (pdfAAllowsAttachments(pdfa)) attachFiles(pdfDoc, opts.attachments, date);
      else fixes.attachmentsSkipped = opts.attachments.map((a) => a.name);
    }
  }

  // The Info dictionary, as the XMP says it. PDF/A-4 has none: the XMP is
  // the metadata.
  if (pdfa?.part === 4) {
    const info = context.trailerInfo.Info;
    if (info instanceof PDFRef) context.delete(info);
    delete (context.trailerInfo as { Info?: unknown }).Info;
  } else {
    pdfDoc.setTitle(meta.title, { showInWindowTitleBar: true });
    if (meta.authors?.length) pdfDoc.setAuthor(meta.authors.join(', '));
    if (meta.description) pdfDoc.setSubject(meta.description);
    if (meta.keywords?.length) pdfDoc.setKeywords([meta.keywords.join(', ')]);
    pdfDoc.setCreator('postext');
    pdfDoc.setProducer('postext-pdf');
    pdfDoc.setCreationDate(date);
    pdfDoc.setModificationDate(date);
  }
  if (meta.lang) pdfDoc.setLanguage(meta.lang);

  const xmp = buildXmp({
    ...meta,
    // The Info `Author` is one string: the XMP holds it as one entry.
    ...(meta.authors?.length ? { authors: [meta.authors.join(', ')] } : {}),
    producer: 'postext-pdf',
    creatorTool: 'postext',
    date,
    documentId: uuid(idBytes),
    ...(pdfa ? { pdfa: { part: pdfa.part, level: pdfa.level } } : {}),
    // PDF/UA-1 is PDF 1.7 at most: a tagged PDF/A-4 file claims no part of
    // it, unless it is PDF/UA-2 (#1995).
    pdfua: opts.tagged && (pdfa?.part !== 4 || !!targets.pdfua2),
    ...(opts.tagged && targets.pdfua2 ? { pdfua2: true } : {}),
    ...(opts.pdfx ? { pdfx: opts.pdfx, trapped: true } : {}),
  });
  setXmpPacket(pdfDoc, xmp);
  return fixes;
}

/** The header a target asks for, or undefined to keep what the writer
 *  sets: PDF 2.0 for part 4 and PDF/UA-2 (#1995), PDF 1.4 for part 1
 *  (#1994). */
export function conformanceHeader(targets: PdfConformanceTargets): '1.4' | '2.0' | undefined {
  return targets.pdfa?.part === 4 || targets.pdfua2 ? '2.0' : targets.pdfa?.part === 1 ? '1.4' : undefined;
}
