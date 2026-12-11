export { resolveJumpMarks } from './build.js';
export { buildDocument, buildDocumentAsync, buildDocumentGen, yieldToEventLoop, BuildCancelledError, createLayoutTapes, type LayoutTapes, type LayoutTapesOptions, type LayoutTapeStats } from './build.js';
export type { BuildDocumentOptions, BuildPassInfo, BuildProgress } from './build.js';
export { continuationAfter, contentOutline, pageFenceIds, laterPageIdsOf } from './continuation.js';
export { computeOutline, computeOutlineFor, outlineFromDoc, outlineKey, sameOutline, hasTocDirective, hasIndexDirective, tocOutline, indexOutline, anchorOutline } from './contents/outline.js';
export { resourceOutline, hasResourceList, outlineResourcesOf, type OutlineResources } from './contents/resourceList.js';
export { hasAnchors, locateAnchors, duplicateAnchors } from './references/anchors.js';
export { locateCarriedOutline, mergeCarriedOutline, carriedPlaces } from './references/carriedOutline.js';
export type { CarriedPlace } from './references/carriedOutline.js';
