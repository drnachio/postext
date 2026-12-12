/**
 * A placed PDF in a PDF/A file (#1997): checked before its page goes in
 * (`inspectPlacedPdf`), changed in place where it can be (`fixPlacedPdf`),
 * and otherwise drawn some other way: an SVG's print master gives way to
 * its SVG, a PDF figure is rasterised by the host (`rasterizePdf`) at the
 * resolution of the SVG raster fallback, else its preview is used. With
 * `archive.onConflict: 'error'` the render stops naming the picture.
 */

import { PDFDocument } from 'pdf-lib';
import { inspectPlacedPdf, placedPdfFindingText, type PlacedPdfFinding, type PlacedPdfRules } from './inspect.js';
import { fixPlacedPdf } from './fix.js';

export { inspectPlacedPdf, placedPdfFindingText, type PlacedPdfFinding, type PlacedPdfProblem, type PlacedPdfRules } from './inspect.js';

/** Draws the first page of a PDF as a PNG of `widthPx` × `heightPx`;
 *  null when it cannot. pdf.js in the Sandbox; postext-pdf has none of
 *  its own. */
export type PdfPageRasterizer = (pdfBytes: Uint8Array, widthPx: number, heightPx: number) => Promise<Uint8Array | null>;

/** How a placed PDF went into the file. `fixed`: as it is, changed in
 *  place; `svg`: its SVG instead (a print master); `rasterised`: drawn by
 *  the host's rasteriser; `preview`: its preview; `asIs`: no other way was
 *  open, and the file does not conform; `placeholder`: it could not be
 *  read at all. */
export type PlacedPdfAction = 'fixed' | 'svg' | 'rasterised' | 'preview' | 'asIs' | 'placeholder';

/** One placed PDF the target changed, for the warning. */
export interface PlacedPdfEntry {
  /** The resource the picture is (its file id when it has none). */
  resourceId: string;
  /** What it held. */
  problems: PlacedPdfFinding[];
  action: PlacedPdfAction;
  /** Resolution of a rasterised picture, pixels per inch. */
  ppi?: number;
}

/** The render's PDF/A target, as the pictures need it. */
export interface PlacedPdfArchive extends PlacedPdfRules {
  /** `PDF/A-2b`, for the messages. */
  label: string;
  /** `archive.onConflict: 'fix'`. */
  fix: boolean;
  rasterizePdf?: PdfPageRasterizer;
  /** Filled as the pictures are placed. */
  entries: PlacedPdfEntry[];
}

/** The error `archive.onConflict: 'error'` stops the render with,
 *  naming the picture. */
export class PlacedPdfConformanceError extends Error {}

/** What to do with a placed PDF: embed this document's first page, or
 *  draw the picture some other way (`other`). */
export type PlacedPdfPlan =
  | { kind: 'embed'; doc: PDFDocument }
  | { kind: 'other'; findings: PlacedPdfFinding[] }
  /** pdf-lib does not read it: placed as without a target. */
  | { kind: 'unreadable' };

/** Load, check and fix a placed PDF for the target. Throws, naming
 *  `resourceId`, when the target says `error` and the page holds anything
 *  the part forbids. */
export async function planPlacedPdf(bytes: Uint8Array, archive: PlacedPdfArchive, resourceId: string): Promise<PlacedPdfPlan> {
  let doc: PDFDocument;
  try {
    doc = await PDFDocument.load(bytes, { ignoreEncryption: true, updateMetadata: false });
  } catch {
    return { kind: 'unreadable' };
  }
  const findings = inspectPlacedPdf(doc, archive);
  const breaks = findings.filter((f) => f.problem !== 'interactive');
  if (!archive.fix && breaks.length > 0) {
    throw new PlacedPdfConformanceError(`postext-pdf: ${archive.label}: the placed PDF of picture "${resourceId}" holds ${breaks.map(placedPdfFindingText).join(', ')}, which the part forbids (archive.onConflict is "error")`);
  }
  if (breaks.some((f) => !f.fixable)) return { kind: 'other', findings };
  fixPlacedPdf(doc, findings, archive.part);
  if (findings.length > 0) archive.entries.push({ resourceId, problems: findings, action: 'fixed' });
  return { kind: 'embed', doc };
}

/** A warning's message for what the pictures needed; undefined when none
 *  needed anything. */
export function placedPdfMessage(archive: PlacedPdfArchive): string | undefined {
  if (archive.entries.length === 0) return undefined;
  const done = (e: PlacedPdfEntry): string => {
    const fixed = e.problems.filter((p) => p.problem !== 'interactive' && p.fixable);
    switch (e.action) {
      case 'fixed': {
        const parts = [
          fixed.some((p) => p.problem !== 'transparency') ? 'fixed in place' : '',
          fixed.some((p) => p.problem === 'transparency') ? 'its transparency flattened with the page' : '',
          e.problems.some((p) => p.problem === 'interactive') ? 'its actions and scripts left out' : '',
        ].filter(Boolean);
        return parts.join(', ');
      }
      case 'svg': return 'its SVG placed instead';
      case 'rasterised': return `rasterised at ${e.ppi ?? 0} ppi`;
      case 'preview': return 'its preview placed instead';
      case 'asIs': return 'placed as it is (no PDF rasteriser was given): the file does not conform';
      case 'placeholder': return 'it could not be read, so a placeholder was drawn';
    }
  };
  const lines = archive.entries.map((e) => {
    const what = e.problems.filter((p) => p.problem !== 'interactive').map(placedPdfFindingText);
    return `"${e.resourceId}" (${what.length ? what.join(', ') : 'actions or scripts'}): ${done(e)}`;
  });
  return `postext-pdf: ${archive.label}: placed PDF pictures checked: ${lines.join('; ')}`;
}
