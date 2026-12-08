/**
 * `postext/geometry` (#1761): text on the page, read from a laid-out
 * document. The calls a host needs (`rangeRects`, `caretRect`, `caretAt`,
 * `wordAt`, `blockAt`, `wordRangeAt`) are on the main entry too; this
 * entry adds the pieces they are built from, for a host that paints its
 * own caret or selection the way the Sandbox does.
 */
export { rangeRects, caretRect, caretAt, blockAt, wordAt, wordRangeAt } from './rangeGeometry.js';
export type { TextRange, TextRect, TextQuad, TextGeometryOptions, CaretLine, CaretHit, CaretRectOptions, BlockHit, WordRangeOptions } from './rangeGeometry.js';
export { sourceToPlainIndex, xForPlainInLine, plainRangeInLine, pixelToSourceOffset, sourceHitAt, spaceWidth, lineEndSpaceAdvance } from './textGeometry.js';
export type { SourceHit } from './textGeometry.js';
export { lineHang, lineCaretEnd, caretXInLine, caretPlaceInLine } from './hangingSpaces.js';
export type { CaretBox, CaretPlace } from './scriptCaret.js';
export type { LineHang } from './hangingSpaces.js';
export { segmentPlainLength, opensWithRepeatedHyphen, addsHyphen, foldRefRuns, segmentGraphemeStarts, warichuOffset, xWithinSegment, offsetWithinSegment } from './segmentText.js';
export type { VDTSegment } from './segmentText.js';
export { findResourceLocation, segmentInResourceLines, segmentInBlockLine, placeLineSegments, xInPlaced, isMirroredPage, resourceBlocksOnPage } from './placement.js';
export type { ResourceLocation, PlacedSegment } from './placement.js';
export { designImageFileIdAtPixel, refResourceIdAtPixel, linkTargetAtPixel, findLinkLocation, pageTargetAtPixel } from './hitTest.js';
export type { LinkTarget } from './hitTest.js';
export { bandTitleBlocks, bandTitleOwner, bandCaretTitles, mirrorsSource, isHiddenUnderBand, bandLineBoxes, bandLineEnd, bandPrefixX, bandCharAtX, bandPlainToSource, bandSourceToPlain } from './bandTitle.js';
export type { BandLineBox, BandCaretTitle } from './bandTitle.js';
export { findCaretBlockIdx, findCarriedCaretBlockIdx } from './caret.js';
export { moveCaret, caretNear, caretLineRange } from './caretMove.js';
export type { CaretMove, CaretMoveOptions, CaretMoved, CaretNearOptions } from './caretMove.js';
export { caretBlocks, caretRuns, caretSpot, caretSpotNear, spotCaret, spotOffset } from './caretText.js';
export type { CaretAffinity, CaretPosition, CaretScope, CaretRun, CaretSpot } from './caretText.js';
export { chipTextAt } from './caretPieces.js';
export { blockFrameMatrix, blockPointShown, intoBlockSpace, fromBlockSpace, toBalloonFrame, fromBalloonFrame } from './frameSpace.js';
export type { FrameAffine, FramePoint, ComposedPageLike } from './frameSpace.js';
export { documentShapingLanguage, measureInLanguage } from './measureLanguage.js';
export * from './balloonText.js';
