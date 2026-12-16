/** Payloads for composed-page identity (#2287) and overlay exercise (#2291) warnings. */
export type ComposedExtraWarningPayload =
  | { kind: 'duplicatePageId'; id: string; firstPage: number; page: number }
  | { kind: 'duplicatePageLabel'; label: string; firstPage: number; page: number }
  | { kind: 'pageLabelOutOfSequence'; label: string; previousLabel: string; expectedLabel: string; page: number }
  | { kind: 'overlayOutsideComposedPage' }
  | { kind: 'overlayFrameUnknown'; frame: string; template: string; page: number }
  | { kind: 'overlayRegionMissing'; page: number }
  | { kind: 'overlayRegionOutOfBounds'; page: number }
  | { kind: 'overlayRegionOverlap'; page: number };
