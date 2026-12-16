import type { LayoutWarning, ContentWarning, ConfigWarning, RenderWarning } from '../../vdt.js';
import type { HeadingDesignCut } from '../sections/headingDesignCuts.js';

/** One-line English message for composed-page identity (#2287), continuation,
 *  spread mismatch, and overlay exercise (#2291) warnings, or `undefined` if
 *  `w` is handled elsewhere. */
export function composedExtraWarningText(
  w: LayoutWarning | ContentWarning | ConfigWarning | RenderWarning | HeadingDesignCut,
): string | undefined {
  switch (w.kind) {
    case 'duplicatePageId':
      return `Duplicate page id "${w.id}" — already declared on page ${w.firstPageIndex + 1}; give each ::::page a unique id`;
    case 'duplicatePageLabel':
      return `Duplicate printed page label "${w.label}" — already printed on page ${w.firstPageIndex + 1}`;
    case 'pageLabelOutOfSequence':
      return `Printed page label "${w.label}" follows "${w.previousLabel}" (expected "${w.expectedLabel}")`;
    case 'continueTargetMissing':
      return w.fromChapter !== undefined
        ? `A story of chapter ${w.fromChapter + 1} jumps to page "${w.target}" (frame "${w.frame}" of template "${w.template}"), and this chapter has no ::::page{id="${w.target}"} fence with a known template — the rest is not set; give the page its fence back, or fix the name in the chapter that sends the story`
        : w.before
        ? `Frame "${w.frame}" of template "${w.template}" jumps to page "${w.target}", which comes before it — the rest goes on on the next page; move the ::::page{id="${w.target}"} fence after this page, or name a later one`
        : `Frame "${w.frame}" of template "${w.template}" jumps to page "${w.target}", and no ::::page{id="${w.target}"} fence follows — the rest goes on on the next page; give a later page fence that id, or fix the name`;
    case 'spreadMismatch':
      return w.templateSpread
        ? `Template "${w.template}" is a spread — the page is laid over two facing pages; write ::::page{template="${w.template}" spread}`
        : `Template "${w.template}" is a single page — the page is laid on one page; drop spread from the fence, or use a template with spread: true`;
    case 'overlayOutsideComposedPage':
      return `Overlay exercise${w.anchor ? ` (#${w.anchor})` : ''} stands outside any ::::page fence — move it inside a composed page or drop overlay`;
    case 'overlayFrameUnknown':
      return `Overlay ${w.slot ? `slot "${w.slot}"` : 'bar'} names frame "${w.frame}", which template "${w.template}" does not have${w.known.length > 0 ? ` (known: ${w.known.join(', ')})` : ''}`;
    case 'overlayRegionMissing':
      return `Overlay slot "${w.slot}" on template "${w.template}" has no valid at="#frame" or rect="x y w h" region`;
    case 'overlayRegionOutOfBounds':
      return `Overlay slot "${w.slot}" on template "${w.template}" runs ${w.excessMm} mm past the page trim`;
    case 'overlayRegionOverlap':
      return `Overlay slot "${w.slot}" overlaps "${w.withSlot}" on template "${w.template}" (${w.overlapMm2} mm²)`;
    case 'decorationPairOverlap':
      return `Decoration "${w.element}" overlaps "${w.withElement}" on template "${w.template}" (${w.overlapMm2} mm²; move ${w.direction} by ${w.displacementPt} pt / ${w.displacementMm} mm)`;
    case 'imageSliceClamped':
      return `Nine-slice insets on "${w.element}" (resource "${w.resourceId}") exceeded the available ${w.axis === 'both' ? 'width and height' : w.axis === 'x' ? 'width' : 'height'} (${w.insetsMm} mm > ${w.availableMm} mm) and were clamped proportionally`;
    default:
      return undefined;
  }
}
