// A placed PDF under a PDF/A target (#1997): checked and fixed in place,
// else drawn some other way (its SVG for a print master; the host's PDF
// rasteriser, then its preview, for a PDF figure). See archive/placed.
import { PDFDocument, type PDFImage } from 'pdf-lib';
import { planPlacedPdf, type PlacedPdfArchive } from '../../../archive/placed/index.js';
import { fixPlacedPdf } from '../../../archive/placed/fix.js';
import type { ResourceImageMap } from '../renderResourceBlock.js';
import { RASTER_DPI, sniffBytes } from './rasterize.js';

export interface PlacedPdfPlacement {
  pdfDoc: PDFDocument;
  archive: PlacedPdfArchive;
  out: ResourceImageMap;
  fileId: string;
  resourceId: string;
  /** Largest placement, points. */
  size: { w: number; h: number };
  /** A print master: the SVG is drawn when the master cannot be fixed. */
  master: boolean;
  /** A raster embedded as the render wants it. */
  embedRaster: (data: Uint8Array, format: 'png' | 'jpeg') => Promise<PDFImage>;
  setImage: (image: PDFImage, data: Uint8Array, format: 'png' | 'jpeg') => Promise<void>;
  preview?: Uint8Array;
}

/** Place a PDF's first page for the target. False when the picture is to
 *  be drawn another way (a master's SVG) or could not be read (the caller
 *  then does as it does without a target). */
export async function placeArchivePdf(bytes: Uint8Array, p: PlacedPdfPlacement): Promise<boolean> {
  const plan = await planPlacedPdf(bytes, p.archive, p.resourceId);
  if (plan.kind === 'unreadable') return false;
  const entry = { resourceId: p.resourceId, problems: plan.kind === 'other' ? plan.findings : [] };
  if (plan.kind === 'embed') {
    const [page] = await p.pdfDoc.embedPdf(plan.doc, [0]);
    if (!page) return false;
    p.out.set(p.fileId, { kind: 'page', page });
    return true;
  }
  if (p.master) {
    p.archive.entries.push({ ...entry, action: 'svg' });
    return false;
  }
  const png = await p.archive.rasterizePdf?.(bytes, (p.size.w / 72) * RASTER_DPI, (p.size.h / 72) * RASTER_DPI).catch(() => null);
  if (png && sniffBytes(png) === 'png') {
    await p.setImage(await p.embedRaster(png, 'png'), png, 'png');
    p.archive.entries.push({ ...entry, action: 'rasterised', ppi: RASTER_DPI });
    return true;
  }
  const kind = p.preview ? sniffBytes(p.preview) : 'unknown';
  if (p.preview && (kind === 'png' || kind === 'jpeg')) {
    await p.setImage(await p.embedRaster(p.preview, kind), p.preview, kind);
    p.archive.entries.push({ ...entry, action: 'preview' });
    return true;
  }
  if (entry.problems.some((f) => f.problem === 'encrypted')) {
    p.archive.entries.push({ ...entry, action: 'placeholder' });
    return true;
  }
  // No other way: what can be fixed is, the rest stays.
  const doc = await PDFDocument.load(bytes, { updateMetadata: false });
  fixPlacedPdf(doc, entry.problems.filter((f) => f.fixable), p.archive.part);
  const [page] = await p.pdfDoc.embedPdf(doc, [0]);
  if (page) p.out.set(p.fileId, { kind: 'page', page });
  p.archive.entries.push({ ...entry, action: 'asIs' });
  return true;
}
