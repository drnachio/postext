// Pictures that carry far more pixels than print needs (#1931).
//
// A book whose figures print at 1000–1500 ppi weighs gigabytes, and every
// preview decodes all of those pixels: a whole-book build then runs out of
// memory and drops figures. The check measures each picture as the page
// sets it — a bitmap's pixels across its body, and each photo an SVG embeds
// across the share of the SVG it is drawn on — against the press's own
// minimum (`print.preflight.minImageResolution`).

import type { VDTDocument } from 'postext';
import type { Warning } from '../types.js';
import type { EmbeddedPicture } from '../../controls/media/svgPictures.js';

/** Reported over this many times the print resolution… */
export const OVER_RESOLUTION_FACTOR = 2;
/** …when the picture's pixels add up to at least this many (an icon
 *  scanned at 1200 ppi costs nothing worth a warning). */
export const OVER_RESOLUTION_MIN_PIXELS = 4_000_000;

interface Pictures {
  /** Pixels across, down, and the share of the body's width shown on. */
  shots: { pxWidth: number; pxHeight: number; share: number }[];
  /** The widest the document sets the picture, in inches. */
  inches: number;
}

const round1 = (n: number) => Math.round(n * 10) / 10;

/** A `pictureOverResolved` entry for each picture `doc` sets at over
 *  {@link OVER_RESOLUTION_FACTOR} times `targetPpi` (measured where the
 *  document sets it largest), carrying {@link OVER_RESOLUTION_MIN_PIXELS}
 *  or more. `svgPictures`: the photos each SVG blob embeds, by file id. */
export function overResolvedPictureWarnings(
  doc: VDTDocument,
  targetPpi: number,
  svgPictures: ReadonlyMap<string, readonly EmbeddedPicture[]> = new Map(),
): Warning[] {
  const dpi = doc.config.page.dpi;
  if (!(dpi > 0) || !(targetPpi > 0)) return [];
  const byResource = new Map<string, Pictures>();
  // Pictures sit in the pages' columns and floats once laid out.
  const placed = [...doc.blocks, ...doc.pages.flatMap((page) => [...page.columns.flatMap((c) => c.blocks), ...(page.floats ?? [])])];
  for (const block of placed) {
    const rb = block.resourceBlock;
    if (!rb || rb.bodyRect.width <= 0) continue;
    const r = rb.resource;
    let shots: Pictures['shots'] | undefined;
    if (rb.kind === 'bitmap' && r.bitmap && r.bitmap.width > 0 && r.bitmap.height > 0) {
      // A picture cropped within its safe area shows part of its pixels.
      shots = [{ pxWidth: r.bitmap.width * (rb.bodySource?.width ?? 1), pxHeight: r.bitmap.height * (rb.bodySource?.height ?? 1), share: 1 }];
    } else if (rb.kind === 'svg' && r.svg?.fileId) {
      const found = svgPictures.get(r.svg.fileId);
      if (found && found.length > 0) shots = found.filter((p) => p.share > 0).map((p) => ({ pxWidth: p.pxWidth, pxHeight: p.pxHeight, share: p.share }));
    }
    if (!shots || shots.length === 0) continue;
    const inches = rb.bodyRect.width / dpi;
    const seen = byResource.get(r.id);
    if (!seen || inches > seen.inches) byResource.set(r.id, { shots, inches });
  }
  const limit = targetPpi * OVER_RESOLUTION_FACTOR;
  const out: Warning[] = [];
  for (const [resourceId, { shots, inches }] of byResource) {
    let ppi = 0;
    let pixels = 0;
    let needed = 0;
    for (const shot of shots) {
      const shotPpi = shot.pxWidth / (shot.share * inches);
      if (!(shotPpi > limit)) continue;
      ppi = Math.max(ppi, shotPpi);
      const px = shot.pxWidth * shot.pxHeight;
      pixels += px;
      needed += px * (targetPpi / shotPpi) ** 2;
    }
    if (pixels < OVER_RESOLUTION_MIN_PIXELS) continue;
    out.push({
      id: `resource-over-resolved-${resourceId}`,
      payload: {
        kind: 'pictureOverResolved',
        resourceId,
        ppi: Math.round(ppi),
        target: targetPpi,
        megapixels: round1(pixels / 1e6),
        // A few thousand pixels would do: said as the least it prints.
        neededMegapixels: Math.max(0.1, round1(needed / 1e6)),
      },
    });
  }
  return out;
}
