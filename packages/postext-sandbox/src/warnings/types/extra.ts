/** Payloads for composed-page identity (#2287) and overlay exercise (#2291) warnings. */
export type ComposedExtraWarningPayload =
  | { kind: 'duplicatePageId'; id: string; firstPage: number; page: number }
  | { kind: 'duplicatePageLabel'; label: string; firstPage: number; page: number }
  | { kind: 'pageLabelOutOfSequence'; label: string; previousLabel: string; expectedLabel: string; page: number }
  | { kind: 'overlayOutsideComposedPage' }
  | { kind: 'overlayFrameUnknown'; frame: string; template: string; page: number }
  | { kind: 'overlayRegionMissing'; page: number }
  | { kind: 'overlayRegionOutOfBounds'; page: number }
  | { kind: 'overlayRegionOverlap'; page: number }
  | { kind: 'decorationPairOverlap'; template: string; fenceIndex: number; element: string; withElement: string; overlapMm2: number; displacementMm: number; displacementPt: number; direction: 'up' | 'down' | 'left' | 'right'; page: number; locale?: string }
  | { kind: 'imageSliceClamped'; element: string; resourceId: string; axis: 'x' | 'y' | 'both'; insetsMm: number; availableMm: number; page: number; template?: string; fenceIndex?: number };

/** What the TypeScript engine laid out while the native one was asked for
 *  (#2805): the whole session, a chapter, the book as one document, a cover
 *  or the edition in `locale`. `reason` in the words of the engine. */
export type EngineWarningPayload = { kind: 'engineFallback'; part: 'session' | 'chapter' | 'book' | 'cover' | 'edition'; reason: string; locale?: string };
