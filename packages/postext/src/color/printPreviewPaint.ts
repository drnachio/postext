// The soft proof of a print preview over a painted page, then its screen
// guides (`RenderPageOptions.printPreview`).
import type { VDTDocument, VDTPage } from '../vdt.js';
import { dimensionToPx } from '../units.js';
import { restoreContext, saveContext } from '../canvas-backend/contextState.js';
import { proofPixels, type PrintPreview } from './softProof.js';

/** The soft proof over the painted page, then its screen guides. */
export function paintPrintPreview(
  ctx: CanvasRenderingContext2D,
  canvas: HTMLCanvasElement,
  page: VDTPage,
  doc: VDTDocument,
  preview: PrintPreview,
  pxPerPagePx: number,
  inset: number,
): void {
  const w = canvas.width;
  const h = canvas.height;
  let image: ImageData;
  try {
    image = ctx.getImageData(0, 0, w, h);
  } catch {
    // A tainted canvas (a cross-origin picture) cannot be read back.
    return;
  }
  proofPixels(image.data, w, h, preview, pxPerPagePx);
  ctx.putImageData(image, 0, 0);

  const guides = preview.guides;
  const marks = preview.marksFor?.(page.index) ?? [];
  if (!guides && marks.length === 0) return;
  saveContext(ctx);
  const line = 1 / pxPerPagePx;
  ctx.lineWidth = line;
  if (guides) {
    const trim = doc.trimOffset;
    const bleed = trim > 0 ? dimensionToPx(doc.config.page.cutLines.bleed, doc.config.page.dpi) : 0;
    const box = (d: number) => [trim + d, trim + d, page.width - 2 * (trim + d), page.height - 2 * (trim + d)] as const;
    ctx.setLineDash([]);
    ctx.strokeStyle = PREVIEW_TRIM_COLOR;
    if (trim > inset) ctx.strokeRect(...box(0));
    if (bleed > 0 && inset === 0) {
      ctx.strokeStyle = PREVIEW_BLEED_COLOR;
      ctx.strokeRect(...box(-bleed));
    }
    if (guides.safeZonePx > 0) {
      ctx.strokeStyle = PREVIEW_SAFE_COLOR;
      ctx.setLineDash([4 * line, 3 * line]);
      ctx.strokeRect(...box(guides.safeZonePx));
    }
  }
  if (marks.length > 0) {
    ctx.setLineDash([]);
    ctx.lineWidth = 2 * line;
    ctx.strokeStyle = PREVIEW_MARK_COLOR;
    ctx.fillStyle = PREVIEW_MARK_FILL;
    for (const m of marks) {
      ctx.fillRect(m.x, m.y, m.width, m.height);
      ctx.strokeRect(m.x, m.y, m.width, m.height);
    }
  }
  restoreContext(ctx);
}

/** Screen-only colours of the print preview's guides. */
const PREVIEW_TRIM_COLOR = '#00a3d9';
const PREVIEW_BLEED_COLOR = '#d9008f';
const PREVIEW_SAFE_COLOR = '#2fa84f';
const PREVIEW_MARK_COLOR = '#e5484d';
const PREVIEW_MARK_FILL = 'rgba(229, 72, 77, 0.12)';
