/**
 * The places a caret can stand on the pages (#1790): the lines of the
 * document's own text in reading order, each cut into the runs it is
 * painted in, and a Markdown offset resolved to one of those places.
 *
 * {@link moveCaret} walks them; {@link caretRect} draws the one an offset
 * and an affinity name. Everything is read from the laid-out document with
 * the placement the backends paint with ({@link placeLineSegments}).
 */
export { caretPieces, caretBlocks, inCaretScope, sameText, caretRuns, lineEdges, runAt } from './caretText/walk.js';
export type { CaretAffinity, CaretPosition, CaretScope, CaretRun } from './caretText/walk.js';
export { isWrittenNote, plainSpanX, plainOf, caretSpot, caretSpotNear, writtenSpot, blockEdge } from './caretText/spots.js';
export type { CaretSpot } from './caretText/spots.js';
export { intoBlockFrame, spotX, spotCaret, sidedCaretRect, spotOffset, affinityAt, lineOrigin } from './caretText/sheet.js';
