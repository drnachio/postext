import type { WarningPayload } from './types.js';

/** How the Checks panel groups warnings, in triage order: what breaks the
 *  output first (missing fonts, figures), then the markup, then the fine
 *  typesetting that is usually many small items. */
export type WarningCategory = 'fonts' | 'figures' | 'markup' | 'design' | 'contrast' | 'typesetting' | 'preflight' | 'jats' | 'system';

export const WARNING_CATEGORY_ORDER: readonly WarningCategory[] = ['fonts', 'figures', 'markup', 'design', 'contrast', 'typesetting', 'preflight', 'jats', 'system'];

/** A contrast finding `contrast.allow` accepts (#1124): the Checks panel
 *  lists it apart and does not count it. */
export function isAcceptedWarning(w: { payload: WarningPayload }): boolean {
  return w.payload.kind === 'contrast' && w.payload.check.accepted !== undefined;
}

/** A note rather than a fault (#1950): GitHub-flavoured Markdown read
 *  into Postext's structures. The Checks panel lists notes apart, after
 *  the rest, and does not count them. */
export function isNoteWarning(w: { payload: WarningPayload }): boolean {
  return w.payload.kind === 'gfmConverted';
}

/** Whether a warning is left out of the counts: an accepted contrast pair
 *  or a note. */
export function isUncountedWarning(w: { payload: WarningPayload }): boolean {
  return isAcceptedWarning(w) || isNoteWarning(w);
}

export function warningCategory(kind: WarningPayload['kind']): WarningCategory {
  switch (kind) {
    case 'preflight':
    case 'pdfArchive':
      return 'preflight';
    case 'contrast':
      return 'contrast';
    // The JATS writer's and its checks' (#2006), in a group of their own.
    case 'jatsCheck':
      return 'jats';
    case 'missingFont':
    case 'missingFontFamily':
    case 'missingFontVariant':
    case 'fontFallback':
    case 'glyphFallback':
    case 'glyphFallbackAt':
    case 'duplicateFontVariant':
    case 'fontFamilyStack':
    case 'missingGlyph':
    case 'variableFontDefaultInstance':
    case 'cffEmbeddedWhole':
      return 'fonts';
    case 'unknownResourceId':
    case 'figureWordsShared':
    case 'duplicateResourceId':
    case 'danglingTypeRef':
    case 'bitmapTooSmall':
    case 'pictureOverResolved':
    case 'floatShrunk':
    case 'floatCropped':
    case 'floatPinMissed':
    case 'pictureBelowPrintSize':
    case 'diagram':
    case 'emptyCaption':
    case 'resourceMoved':
    case 'hereNotEmbedded':
    case 'paragraphCitedInNote':
    case 'textWrap':
    case 'unknownTableStyle':
    case 'raggedTableGrid':
    case 'videoWithoutPoster':
    case 'videoWithoutUrl':
    case 'videoUrlInvalid':
    case 'missingImage':
    case 'gfmImageUnresolved':
    case 'gfmInlineImage':
    case 'svgFontUnavailable':
    case 'svgFontsTooLarge':
    case 'comicUnknownArt':
    case 'comicPanelLetterbox':
    case 'comicAnchorOutsideSafeArea':
      return 'figures';
    case 'headerFooterUnknownPlaceholder':
    case 'headerFooterMetadataMissing':
    case 'designCyclicAnchor':
    case 'designDanglingAnchor':
    case 'designTextClipAlwaysTruncates':
    case 'designTextTruncated':
    case 'headingSpanWithoutBreak':
    case 'headingAdvancedWithoutTitleText':
    case 'sideColumnPercentClamped':
    case 'columnCountClamped':
    case 'cjkGridClamped':
    case 'unknownNumberFormat':
    case 'unknownNumerals':
    case 'lineNumbersUnsupported':
    case 'wrapUnsupported':
    case 'unknownConfigKey':
    case 'unknownConfigValue':
    case 'calloutStyleExtendsUnknown':
    case 'calloutStyleExtendsCycle':
    case 'chapterStyleBookSetting':
    case 'configTypeMismatch':
    case 'templateDuplicate':
    case 'templateExtendsCycle':
    case 'templateExtendsUnknown':
    case 'frameDuplicate':
    case 'frameStyleUnknown':
    case 'frameAnchorUnknown':
    case 'frameMinMax':
    case 'groupFrameUnknown':
    case 'groupFrameTwice':
    case 'frameChainLoop':
    case 'overflowTargetUnknown':
    case 'labelStyleUnknown':
    case 'contentInConfig':
    case 'pdfConformanceConflict':
    case 'headingDesignCut':
    case 'headingClaimsColumn':
      return 'design';
    case 'looseLine':
    case 'cjkLooseLine':
    case 'raggedLine':
    case 'unbreakableWordOverflow':
    case 'numberOverflow':
    case 'wordDividedByCharacter':
    case 'wordDividedBySyllable':
    case 'joiningScriptLetterSpacing':
    case 'cjkMarksExceedLeading':
    case 'rubyExceedsLeading':
    case 'kuntenExceedsLeading':
    case 'arabicMarksExceedLeading':
    case 'calloutOverflow':
    case 'alphaPdfOverflow':
    case 'chipOverlap':
    case 'lineNumberOverlap':
    case 'glossaryMarginUnplaced':
    case 'dropCap':
    case 'codeOverflow':
    case 'exerciseOverflow':
    case 'columnsTooNarrow':
    case 'afterText':
    case 'unplaced':
    case 'shortListSplit':
    case 'stack':
    case 'citationBreak':
    case 'operatorBreak':
    case 'wordTie':
    case 'hyphenLadder':
    case 'lastWordDivided':
    case 'openerFloat':
    case 'tocGroupSplit':
    case 'parityCascade':
    case 'hyphenationFallback':
    case 'comicBalloonOverflow':
    case 'frameOverflow':
    case 'frameContinuationLimit':
    case 'continueTargetMissing':
    case 'frameCovered':
    case 'frameOutsideArea':
    case 'decorationOverlap':
    case 'decorationPairOverlap':
    case 'imageSliceClamped':
    case 'duplicatePageId':
    case 'duplicatePageLabel':
    case 'pageLabelOutOfSequence':
    case 'overlayOutsideComposedPage':
    case 'overlayFrameUnknown':
    case 'overlayRegionMissing':
    case 'overlayRegionOutOfBounds':
    case 'overlayRegionOverlap':
    case 'folioMissing':
      return 'typesetting';
    case 'storageUnavailable':
    case 'engineFallback':
      return 'system';
    case 'math':
    case 'condition':
    case 'glossary':
    case 'glossaryUnmarkedUse':
    case 'articleMetadata':
      return 'markup';
    default:
      return 'markup';
  }
}
