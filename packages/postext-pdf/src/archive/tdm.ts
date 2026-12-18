/**
 * W3C TDMRep in a PDF that declares no PDF/A part (#2413). A PDF/A file
 * carries `tdm:reservation` and `tdm:policy` in the packet `writeConformance`
 * builds (with its extension schema); any other file gets them here:
 *
 * - a file with a packet (PDF/UA's, PDF/X's) gets one more
 *   `rdf:Description` for the `tdm` properties, and the `xmp:` dates when
 *   the packet has none, so `xmp:ModifyDate` and the Info `ModDate` agree;
 * - a file with none gets a packet of its own with the title, the dates and
 *   the TDMRep properties.
 *
 * The packet is left uncompressed, as XMP readers expect.
 */

import { PDFName, PDFRawStream, PDFRef, decodePDFRawStream, type PDFDocument } from 'pdf-lib';
import { TDMREP_XMP_NAMESPACE, type TdmReservation } from 'postext';
import { buildXmp, tdmProperties, xmpDate } from './xmp.js';

export interface TdmPacketInput {
  tdm: TdmReservation;
  title: string;
  lang?: string;
  /** `RenderToPdfOptions.date`; else now. */
  date?: Date;
}

/** The date to the second: XMP and the Info dictionary must agree. */
function toSecond(d: Date): Date {
  return new Date(Math.floor(d.getTime() / 1000) * 1000);
}

/** The text of the catalog's packet, if it has one. */
function packetText(pdfDoc: PDFDocument): string | undefined {
  const stream = pdfDoc.catalog.lookup(PDFName.of('Metadata'));
  if (!(stream instanceof PDFRawStream)) return undefined;
  return new TextDecoder().decode(decodePDFRawStream(stream).decode());
}

/** Write the TDMRep properties into the file's XMP packet. */
export function writeTdmXmp(pdfDoc: PDFDocument, input: TdmPacketInput): void {
  const existing = packetText(pdfDoc);
  const end = existing?.lastIndexOf('</rdf:RDF>') ?? -1;
  let xmp: string;
  if (existing && end >= 0) {
    const lines = tdmProperties(input.tdm);
    let ns = ` xmlns:tdm="${TDMREP_XMP_NAMESPACE}"`;
    if (!existing.includes('<xmp:ModifyDate>')) {
      const date = toSecond(input.date ?? new Date());
      pdfDoc.setCreationDate(date);
      pdfDoc.setModificationDate(date);
      const when = xmpDate(date);
      ns += ' xmlns:xmp="http://ns.adobe.com/xap/1.0/"';
      lines.push(`<xmp:CreateDate>${when}</xmp:CreateDate>`, `<xmp:ModifyDate>${when}</xmp:ModifyDate>`, `<xmp:MetadataDate>${when}</xmp:MetadataDate>`);
    }
    const description = `<rdf:Description rdf:about=""${ns}>\n${lines.join('\n')}\n</rdf:Description>\n`;
    xmp = existing.slice(0, end) + description + existing.slice(end);
  } else {
    const date = toSecond(input.date ?? new Date());
    pdfDoc.setCreationDate(date);
    pdfDoc.setModificationDate(date);
    xmp = buildXmp({
      title: input.title,
      ...(input.lang ? { lang: input.lang } : {}),
      producer: 'postext-pdf',
      creatorTool: 'postext',
      date,
      tdm: input.tdm,
    });
  }
  setXmpPacket(pdfDoc, xmp);
}

/** Make `xmp` the catalog's `/Metadata` stream, uncompressed. A packet
 *  written before (the tagged file's, PDF/X's) is replaced in its object,
 *  so the file carries one packet, not an orphan beside the new one. */
export function setXmpPacket(pdfDoc: PDFDocument, xmp: string): void {
  const context = pdfDoc.context;
  const metadata = context.stream(new TextEncoder().encode(xmp), { Type: 'Metadata', Subtype: 'XML' });
  const ref = pdfDoc.catalog.get(PDFName.of('Metadata'));
  if (ref instanceof PDFRef) context.assign(ref, metadata);
  else pdfDoc.catalog.set(PDFName.of('Metadata'), context.register(metadata));
}
