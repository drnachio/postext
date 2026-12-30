export { POSTEXT_VERSION } from './version.js';
export { createLayout } from './createLayout.js';
export { registerCodeHighlighter, highlightCode, builtinCodeLanguage } from './code/highlight.js';
export { fencedCodeLines } from './parse/codeFence.js';
export type { CodeHighlighter, CodeToken } from './code/highlight.js';
export { buildDocument, buildDocumentAsync, resolveJumpMarks, BuildCancelledError, continuationAfter, contentOutline, pageFenceIds, laterPageIdsOf, computeOutline, computeOutlineFor, outlineFromDoc, outlineKey, sameOutline, hasTocDirective, hasIndexDirective, tocOutline, indexOutline, anchorOutline, resourceOutline, hasResourceList, outlineResourcesOf, type OutlineResources, hasAnchors, locateAnchors, duplicateAnchors, mergeCarriedOutline, carriedPlaces, createLayoutTapes, type LayoutTapes, type LayoutTapesOptions, type LayoutTapeStats } from './pipeline/index.js';
export type { CarriedPlace } from './pipeline/index.js';
export type { BuildDocumentOptions } from './pipeline/index.js';
export type { ConfigOverride } from './defaults/configLayers.js';
export { formatFootnoteNumber, footnoteFormatOf, footnoteSymbol, DEFAULT_FOOTNOTE_SYMBOLS } from './pipeline/references/footnotes.js';
export type { FootnoteFormat } from './pipeline/references/footnotes.js';
export { renderToCanvas, renderPage, renderPageToCanvas, composeThrough, cutDieShapes, registerResourceImage, unregisterResourceImage, clearResourceImages, getResourceImage, registerVerticalAlternates, unregisterVerticalAlternates, loadVerticalAlternates, verticalTwinName, VERTICAL_ALTERNATE_SAMPLE, renderFinishMask, applyFinishPreview, finishMaskSvg, paintPageAreas, type PaintPageAreasOptions, type PaintPageAreasResult, type PaintedPage, type RenderPageOptions, type ResourceImageSource, type RegisterResourceImageOptions, type VerticalAlternatesFace, type FinishMask, type FinishMaskOptions, type FinishMaskPass, type FinishMaskCanvas, type FinishPreviewMode, type ComposeThroughOptions, type PageImageSource } from './canvas-backend/index.js';
export { renderToHtml, renderToHtmlIndexed, anchoredResourceIds, HTML_TEXT_RESET, tintHex, tintFilterElement, renderHtmlBook, htmlBookFiles, htmlFontFaceRule, redistributableFaces, fontNoteWarning, clearVarnishPaints, renderHtmlBookVersions, htmlVersionLabel, htmlVersionPageSources, versionSwitchWords, VERSION_PARAM } from './html-backend/html-backend.js';
export { renderComicHtml, comicPanelSvg } from './html-backend/htmlComic.js';
export type { ComicHtmlPaint, ComicPanelSvgOptions } from './html-backend/htmlComic.js';
export type { RenderHtmlOptions, HtmlRenderIndex, HtmlRenderIndexPage, RenderHtmlBookOptions, HtmlBookFace, HtmlBookFile, HtmlBookFontNote, HtmlBookWarning, HtmlBookVersion, RenderHtmlBookVersionsOptions, VersionSwitchWords } from './html-backend/html-backend.js';
export { dimensionToPx } from './units.js';
export { computePageTextExtent } from './vdt.js';
export { columnRuleSegments, footnoteRuleSegments, pageColumnRule } from './paint/columnRule.js';
export type { FootnoteRuleSegment, ColumnRuleSegment } from './paint/columnRule.js';
export { cropMarkSegments } from './paint/cropMarks.js';
export * from './color/index.js';
export { preflightDocument, placedImageResolutions, officeMarginIssues, type OfficeMarginElement, type OfficeMarginPart, type PreflightIssue, type PreflightKind, type PreflightOptions, type PreflightSeverity, type PlacedImageResolution } from './checks/preflight.js';
export { bookCrossRefTargets, crossRefLabelIssues, type CrossRefTarget, type CrossRefTargets, type CrossRefLabelIssue } from './checks/crossRefLabels.js';
export {
  contrastDocument, contrastPairs, contrastMedia, contrastRatio, contrastThreshold,
  relativeLuminance,
  isLargeText,
  blendColors,
  printContrastRatio,
  printLuminance,
  printSeparation,
} from './checks/contrast.js';
export type { ContrastAccepted, ContrastIssue, ContrastKind, ContrastMedium, ContrastOptions, ContrastPair, ContrastRole, PrintContrastContext, ReversedTextReason } from './checks/contrast.js';
export { bitmapResolutionFor, effectiveBitmapResolution, bitmapLayoutSize, isPlaceholderResolution } from './bitmapResolution.js';
export { bitmapResolutionOf } from './defaults/layout.js';
export { bitmapInfo, bitmapSize } from './bundle/index.js';
export type { BitmapInfo, BitmapFileResolution, BitmapResolutionSource } from './bundle/index.js';
// Contour wrap (#883): the shape of a picture text runs round, traced by
// the host from the file (the layout reads pictures by their size only).
export {
  traceResourceContour,
  withContourTrace,
  traceAlpha,
  decodePngAlpha,
  polygonRows,
  contourRowsOf,
  contourThreshold,
  DEFAULT_CONTOUR_THRESHOLD,
} from './contour/index.js';
export type { AlphaRaster, ContourRows, RgbaPixels, TraceContourOptions } from './contour/index.js';
export type { CropMarkSegment } from './paint/cropMarks.js';
export { columnClipRect, designOverlayOverhang, headingDesignOverhangAbove, hangingPunctuationOverhang } from './paint/columnClip.js';
export { lineInkExtent } from './paint/lineInk.js';
export { textDots, clearTextDots } from './paint/textDots.js';
export type { TextDots, TextDotsRequest } from './paint/textDots.js';
// The pieces of a word set as the word the layout measured (#770): the one
// rule of the canvas, the HTML and the PDF.
export { joinedWordPieces, lineWordSegments, lineWordSegmentsInOrder, cellsOf, type WordPiece, type SetLine } from './paint/wordPieces.js';
export * from './ahead/index.js'; // #1792: the edited paragraph laid out ahead of the build
export { segmentPlainLength } from './paint/segmentPlainLength.js'; export * from './geometry/rangeGeometry.js'; export * from './geometry/caretMove.js'; export type { CaretAffinity, CaretPosition } from './geometry/caretText.js'; // #1761, #1790: text on the page; more on postext/geometry
export { pageDisplayList, documentDisplayList, type DisplayRect, type DisplaySource, type DisplayRun, type DisplayLine, type DisplayItem, type DisplayPage, type DisplayListOptions, type LineAlign, type DisplayAnnotation, type DisplayRuby, type DisplayKunten, type DisplayChipBox, type DisplaySwatch } from './paint/displayList/index.js';
export { applyCjkGrid, cjkGridGeometry, cjkGridCells, CHARACTER_GRID_COLOR, type CjkGridGeometry, type CjkGridCells } from './pipeline/text/cjkGrid.js';
export { balancingOnByDefault, avoidWidowsByDefault, avoidOrphansByDefault } from './pipeline/config.js';
export { renderTemplateNumber } from './pipeline/resources/resourceNumbering.js';
export { bandOutline, dashedPieces, outlineToSvgPath, type BandShape, type OutlineCommand } from './marks/markGeometry.js';
export { findLooseLines, drawLooseLines, lineLooseness, lineWordSpacing, type LooseLine, type FindLooseLinesOptions, type DrawLooseLinesOptions } from './checks/looseLines.js';
export { findStacks, findHyphenFaults, findSpaceBreaks, type Stack, type StackRange, type FindStacksOptions, type HyphenFault, type FindHyphenFaultsOptions, type SpaceBreakFault, type FindSpaceBreaksOptions } from './checks/compositionRules.js';
export { primaryFontFamily } from './measure/font.js';
export { buildFontString, setSymbolFont, symbolFont, withSymbolFont, measureBlock, measureRichBlock, measureGlyphWidth, initHyphenator, clearMeasurementCache, createMeasurementCache, cachedMeasureBlock, cachedMeasureRichBlock, setCjkLineBreak, getCjkLineBreak, setCjkComposition, getCjkComposition, cjkCompositionOf, punctuationAdvance, punctuationSide, PLAIN_CJK_COMPOSITION, lineBreakHash, parseGivenBreaks, formatGivenBreaks, stampGivenBreakHashes } from './measure/index.js';
export type { CjkComposition, PunctuationSide, GivenLineBreak } from './measure/index.js';
export type { BreakTrace, LineInsetStep, LineWidthStep, MeasuredBlock, MeasureBlockOptions, MeasurementCache } from './measure/index.js';
export { hyphenateText, hyphenateByDictionary, setHyphenationLocale, setHyphenationRules, normalizeHyphenationExceptions, normalizeExceptionsByLanguage, HYPHENATION_LOCALES, matchHyphenationLocale, setHyphenationLimits, hyphenationLanguageLimits, ALL_LANGUAGES_KEY, parseHyphenationExceptionsFile, formatHyphenationExceptionsFile, mergeHyphenationExceptions, mergeHyphenationExceptionsFile, hyphenationExceptionsFor, withHyphenationExceptions } from './hyphenation/hyphenate.js';
export type { HyphenationRules, HyphenationExceptionsFile, HyphenationExceptionsMerge, HyphenationExceptionsFileMerge } from './hyphenation/hyphenate.js';
export { DOCUMENT_LANGUAGES, isCjkLanguage, isJapaneseLanguage, isUnhyphenatedLanguage, localeScript, chineseScriptOf, cjkRegionOf, stringsKeyOf, sameContentLocale, matchContentLocale, canonicalLocaleTag, hyphenationFallbackOf, renderLangOf, documentLanguageOf, shapingLanguageOf, shapingTagOf, stringsFor, directionOf, comicsLocaleDirection, defaultNumeralsFor } from './hyphenation/locale.js';
export type { DocumentLanguage } from './hyphenation/locale.js'; export { QUOTE_PAIRS, quotePairsFor, resolveTypographyConfig } from './defaults/text/typography.js';
export { parseMarkdown } from './parse/index.js';
export { gfmContent, withGfmResources, imageResourceFor, normalizeGfm, type NormalizedGfm, UNNUMBERED_RESOURCE_TYPE_ID } from './pipeline/resources/gfm.js';
export { addRow, addColumn, removeRow, removeColumn, mergeCells, unmergeCell, setCellContent, setCellImage, setCellBackground, setAlignment, parseTSV, tableGridIssues, transposeTable } from './table/index.js';
export type { CellPos, CellRange, ParseTSVOptions, TableGridIssue } from './table/index.js';
export { collectContentWarnings, formatWarning } from './pipeline/contentWarnings.js';
export { collectHeadingDesignCuts, type HeadingDesignCut } from './pipeline/sections/headingDesignCuts.js';
export { isGradientFill, paintFillFallbackColor, gradientOfFill, linearEndpointsFromAngle, resolveGradientFill, gradientBoxCoords, gradientCanvasStyle, gradientCss, gradientSvgDef, mapGradientFillColors, mapVdtGradientColors, paintFillsEqual, type VDTGradient, type VDTGradientStop } from './design/gradient.js'; export { DESIGN_BLEND_MODES } from './types/fill.js'; export { computeNineSlice, type NineSliceInput, type NineSliceInsetsPx, type NineSliceClamped, type NineSliceResult } from './design/nineSlice.js';
export { normalizeSafeArea, resourceSafeArea, safeAreaHeightRange, safeAreaSource, uncroppedPictureBox, resourceCrop } from './pipeline/resources/safeArea.js';
export {
  parseComicSplit, serializeComicSplit, moveComicSplitLine, splitComicCell, mergeComicCells, comicSplitLines, comicSplitLeaves, comicSplitListAt, COMIC_MIN_CELL_PERCENT,
  parseComicScript, parseComicPoint, readBalloonText, parseComicFence, isComicFence, COMIC_FENCES,
  comicGeometry, pointInPolygon, polygonBBox, physicalSide,
  comicArtCrop, comicCropFeasibleRange, comicArtPointToPage, comicArtRectToPage, anchorsOutsideSafeArea,
  layoutComicPage, comicViewerLeaf, letterPanels, comicPageDirection, comicPanelPadding, parseComicDimension, comicPageLayoutWarnings,
  comicSourceWarnings, COMIC_RESERVED_KEYS,
  layoutComicFrame, comicPageFrame, layoutComicStrip, comicStripPlacement, comicStripExtent, comicStripAspect, comicSplitGrid, parseComicAspect, parseComicStripWidth, parseComicStripAlign, comicStripWidth, comicStripOffset,
  layoutComicSpread, isComicSpread,
  translateComicPage, translateComicPanel, translateComicSplitter, translateComicBalloon, translateComicFrame, translateSvgPath, comicBlockOnSheet, pageComics,
  comicElementId, comicFrameElementId, comicBalloonElementId, comicFrameName, isComicTextPanel, comicBoxStyle, comicFrameSpecs, comicTextPanelsSupported,
  comicLetteringStyle, comicLetteringLocale, comicLetteringVertical, comicFontFamilies, markdownHasComics,
  letterPanel, letterPanelDetailed, presetLetteringStyles,
  comicBalloonKind, comicBalloonText, comicBalloonMatrix, comicSpeakerName, comicBalloonGroups, comicPanelPathData, comicBorderPathData, polygonPathData, comicPanelContinues, isComicSpreadPartner, joinComicSpread,
} from './comics/index.js';
export type {
  ComicSplitAxis, ComicSplitSize, ComicSplitItem, ComicSplitList, ComicSplitToken, ComicSplitIssue, ComicSplitParse, ComicScriptLine,
  ComicCell, ComicSplitLine, ComicGeometry, ComicGeometryInput, ComicFrameSide, ComicCropInput, ComicCrop, ComicPageContext, LetterPanelsInput,
  LetteringItem, LetteringPanel, LetteringStyle, LetteringAnchor, LetteringDiagnostic, LetteringResult, LetteringEnv,
  ComicPageSource, ComicPanelSource, ComicScriptItem, ComicScriptRole, ComicSourceRange, ComicTailSide,
  ComicFrameContext, ComicFrameSpec, ComicStripPlacement, ComicStripContext, ComicStripAlign, ComicSpreadContext, ComicSpreadPage, ComicBalloonKind,
} from './comics/index.js';
export { renderComicPanels, renderComicPanel, comicPanelPath, comicRoughBorder, renderComicBalloons, renderComicBalloon, renderComicPage } from './canvas-backend/comic.js';
export { DEFAULT_PANEL_STYLE, DEFAULT_COMIC_GUTTER, DEFAULT_LETTERING_STATIC, DEFAULT_BALLOON_STYLES, DEFAULT_BALLOON_STYLE_IDS, defaultComicFont, defaultComicSfxFont, resolveComicsConfig, resolvedComics, comicReadingDirection, pickPanelStyle, pickBalloonStyle, stripComicsDefaults } from './defaults/comics.js';
export type { ComicDirectionContext } from './defaults/comics.js';
export { layoutVideo, playMarkTriangle, qrModuleRuns } from './pipeline/resources/videoOverlay.js';
export { encodeQr } from './video/qr.js';
export { coordinateVideoPlayback, playsAlongside, videosToPause, VIDEO_PLAYBACK_SCRIPT } from './video/playback.js';
export { attachExercises, checkExerciseSlot, exercisePoints, exerciseSolutionValue, isGradedSlot, normalizeAnswer, EXERCISE_RUNTIME, EXERCISE_SCRIPT, type AttachExercisesOptions, type ExerciseAnswersSnapshot, type ExerciseFeedback, type ExerciseResult, type ExerciseResultSlot, type ExerciseStore, type ExerciseValue, type PostextExercisesHandle } from './exercises/runtime.js';
export { exerciseAnswerKey, exerciseDataJson, exerciseDataOf, stripExerciseKeys, type ExerciseAnswerKey, type ExerciseAnswerKeyEntry, type ExerciseData, type ExerciseDigital, type ExerciseDigitalStyleInfo, type ExerciseDigitalWords } from './exercises/digital.js';
export type { ExerciseGridInfo, ExerciseRecord, ExerciseSlot, ExerciseSlotKind, OverlayRect } from './exercises/record.js';
export type { QrMatrix, QrErrorCorrection } from './video/qr.js';
export { parseVideoUrl, videoWatchUrl, resourceVideoLink, videoEmbedUrl, videoEmbedAllow, videoElementAttributes, mediaFragment, videoMimeType, videoFormatOfUrl, resourceVideoFormat, isHlsMimeType, HLS_MIME_TYPE, youtubePosterUrls } from './video/url.js';
export type { ParsedVideoUrl } from './video/url.js';
export { extractFrontmatter, metadataText } from './parse/frontmatter.js';
export type { FrontmatterError, ParsedFrontmatter } from './parse/frontmatter.js';
export { styledLinkOf, lineLinkUnderlines } from './marks/linkUnderline.js';
export { BOOK_PAGE_KEYS, BOOK_WIDE_KEYS, BOOK_OWN_KEYS, isBookWideKey, isBookOwnKey, isBookPageKey, DEFAULT_PAGE_CONFIG, DEFAULT_CUT_LINES, DEFAULT_PAGE_NUMBERING, PAGE_SIZE_PRESETS, resolvePageConfig, DEFAULT_LAYOUT_CONFIG, DEFAULT_FLOAT_MIN_SCALE, MAX_PIN_PAGE_OFFSET, DEFAULT_MAX_TOP_FRACTION, DEFAULT_TEXT_WRAP, DEFAULT_COLUMN_RULE, DEFAULT_COLUMN_BALANCING, resolveLayoutConfig, stripLayoutDefaults, DEFAULT_BODY_TEXT_CONFIG, DEFAULT_HYPHENATION_CONFIG, DEFAULT_BLOCKQUOTE_CONFIG, DEFAULT_VERSE_CONFIG, resolveVerseConfig, stripVerseDefaults, resolveBodyTextConfig, stripBodyTextDefaults, hyphenationEqual, DEFAULT_HEADINGS_CONFIG, resolveHeadingsConfig, stripHeadingsDefaults, resolveTableStyleConfig, stripTableStyleDefaults, resolveTableStylesConfig, stripTableStylesDefaults, pickTableStyle, defaultTableContinuationStrings, resolveCaptionStyleConfig, stripCaptionStyleDefaults, mergeCaptionStyle, defaultCaptionLabels, DEFAULT_DIAGRAM_STYLE_CONFIG, resolveDiagramStyleConfig, stripDiagramStyleDefaults, DEFAULT_SCORE_STYLE_CONFIG, resolveScoreStyleConfig, resolveScoreStylesConfig, pickScoreStyle, stripScoreStyleDefaults, stripScoreStylesDefaults, DEFAULT_VIDEO_STYLE_CONFIG, DEFAULT_VIDEO_PLAYER_OPTIONS, resolveVideoStyleConfig, resolveVideoPlayerOptions, stripVideoStyleDefaults, DEFAULT_PARAGRAPH_STYLES, resolveParagraphStylesConfig, stripParagraphStylesDefaults, DEFAULT_CALLOUT_STYLES, DEFAULT_CALLOUT_STYLE_STATIC, resolveCalloutStylesConfig, stripCalloutStylesDefaults, inheritCalloutStyles, calloutStyleChain, DEFAULT_CHIP_STYLES, DEFAULT_CHIP_STYLE_STATIC, resolveChipStylesConfig, stripChipStylesDefaults, pickChipStyle, DEFAULT_CHARACTER_STYLES, DEFAULT_CHARACTER_STYLE_STATIC, resolveCharacterStylesConfig, stripCharacterStylesDefaults, pickCharacterStyle, DEFAULT_MARK_STYLES, DEFAULT_MARK_STYLE_STATIC, resolveMarkStylesConfig, stripMarkStylesDefaults, pickMarkStyle, DEFAULT_UNORDERED_LISTS_STATIC, resolveUnorderedListsConfig, stripUnorderedListsDefaults, DEFAULT_ORDERED_LISTS_STATIC, resolveOrderedListsConfig, stripOrderedListsDefaults, DEFAULT_MATH_CONFIG, resolveMathConfig, stripMathDefaults, dimensionsEqual, colorsEqual, resolveColorValue, paletteTintHex, tintedEntryValue, tintPaperOf, applyPaletteToConfig, applyPaletteToResolvedConfig, DEFAULT_COLOR_PALETTE, DEFAULT_MAIN_COLOR, DEFAULT_MAIN_COLOR_ID, DEFAULT_MAIN_COLOR_NAME, DEFAULT_MAIN_COLOR_HEX, cloneDefaultColorPalette, isDefaultColorPalette, stripPageDefaults, stripConfigDefaults, DEFAULT_DEBUG_CONFIG, FIT_MARKS_MODES, resolveDebugConfig, stripDebugDefaults, DEFAULT_CANVAS_VIEWER_CONFIG, CANVAS_VIEWER_MAX_GAP, resolveCanvasViewerConfig, stripCanvasViewerDefaults, DEFAULT_HTML_VIEWER_CONFIG, resolveHtmlViewerConfig, stripHtmlViewerDefaults, mergeConfigOverrides, applyHtmlViewerOverrides, mergeConfigLayers, diffConfigLayers, leastConfigOverride, commonConfig, overridePaths, sameConfig, REMOVE_ENTRY, DEFAULT_PDF_GENERATION_CONFIG, resolvePdfGenerationConfig, resolvePdfArchiveConfig, stripPdfGenerationDefaults, DEFAULT_EPUB_GENERATION_CONFIG, DEFAULT_EPUB_IMAGES_CONFIG, DEFAULT_EPUB_DELIVERY_CONFIG, KDP_DELIVERY_RATES, KDP_MARKETPLACES, resolveEpubGenerationConfig, resolveEpubImagesConfig, resolveEpubDeliveryConfig, stripEpubGenerationDefaults, estimateEpubDelivery, DEFAULT_BRAILLE_CONFIG, BRAILLE_CODES, BRAILLE_GRADES, BRAILLE_MATH_CODES, brailleCodeFor, resolveBrailleConfig, stripBrailleDefaults, FOLIO_PAPER_STOCKS, FOLIO_MAX_TILT, DEFAULT_FOLIO_CONFIG, isNewspaperSizePreset, folioDefaultsFor, folioForTrim, resolveFolioConfig, resolvePagePaper, stripFolioDefaults, wrapFolioYaw, DEFAULT_HEADER_FOOTER_SLOT, DEFAULT_HEADER_SLOT, DEFAULT_FOOTER_SLOT, DEFAULT_TEXT_ELEMENT, DEFAULT_RULE_ELEMENT, resolveHeaderFooterConfig, stripHeaderFooterDefaults, defaultResourceTypes, defaultVideoResourceType, defaultExampleResourceType, effectiveResourceTypes, numberingConfigOf, numberingScopeOf, DEFAULT_PARTS_CONFIG, resolvePartsConfig, stripPartsDefaults, DEFAULT_HEADING_STYLES, resolveHeadingStylesConfig, stripHeadingStylesDefaults, DEFAULT_TOC_CONFIG, resolveTocConfig, stripTocDefaults, DEFAULT_FOOTNOTES_CONFIG, resolveFootnotesConfig, stripFootnotesDefaults, parseFootnoteNumberFormat, DEFAULT_LINE_NUMBERS_CONFIG, resolveLineNumbersConfig, stripLineNumbersDefaults, defaultLineNumbersRestart, DEFAULT_CODE_STYLE, DEFAULT_CODE_TOKENS, CODE_TOKEN_KINDS, CODE_OVERFLOWS, DEFAULT_CODE_CALLOUTS, CODE_CALLOUT_GLYPHS, CODE_CALLOUT_SHOWS, resolveCodeStyleConfig, resolvedCodeStyle, stripCodeStyleDefaults, resolveCrossRefsConfig, stripCrossRefsDefaults, DEFAULT_CITATIONS_CONFIG, resolveCitationsConfig, stripCitationsDefaults, DEFAULT_DIAGRAMS_CONFIG, DEFAULT_RESOLVED_DIAGRAMS, resolveDiagramsConfig, stripDiagramsDefaults, diagramsOf, DEFAULT_LINKS_CONFIG, DEFAULT_LINK_STYLE_OUTPUTS, LINK_STYLE_OUTPUTS, resolveLinksConfig, resolveLinkStyleConfig, linkStyleFor, stripLinksDefaults, DEFAULT_INDEX_CONFIG, resolveIndexConfig, stripIndexDefaults, DEFAULT_CJK_CONFIG, resolveCjkConfig, stripCjkDefaults, defaultCjkLineBreak, defaultCjkPunctuationWidth, defaultCjkCompression, defaultCjkEmphasis, defaultCjkBookTitleMark, defaultCjkBookTitleBrackets, defaultCjkEmphasisMark, defaultCjkWarichuBrackets, defaultCjkHangingPunctuation, defaultCjkSpaceAfterQuestion, defaultCjkParagraphStartBracket, defaultCjkRubyOverhang, defaultCjkRubyAlign, defaultCjkLatinSpacingEdge, DEFAULT_CONDITION_OUTPUT, hasConditions, resolveConditionsConfig, stripConditionsDefaults, audienceOf, DEFAULT_GLOSSARY_CONFIG, DEFAULT_GLOSSARY_MARGIN_CONFIG, resolveGlossaryConfig, resolveGlossaryMarginConfig, stripGlossaryDefaults } from './defaults/index.js'; export * from './glossary/index.js'; export * from './conformance/index.js'; export { applyConditions, parseCondition, evaluateCondition, conditionAxes, OUTPUT_VALUES, conditionWarnings, conditionWarningText, fillConfigVariables, configVariableUses, reviewLegend, reviewAxisColor, reviewStyleId, REVIEW_STYLE_PREFIX, type ReviewLegendEntry, type ConditionContext, type ConditionIssue, type ConditionResult, type ConditionTerm, type ConditionalRange, type VariableUse, type ConditionExpr, type ConditionScope, type ConditionProblem, type ConditionWarning, type ConditionWarningProblem } from './conditions/index.js';
// Exercises (#1226): the styles and book settings as the engine resolves them.
export { DEFAULT_EXERCISE_STYLES, exerciseWords, resolveExerciseStylesConfig, resolveExercisesConfig, stripExerciseStylesDefaults, stripExercisesDefaults, CHAPTER_STYLE_KEY, blankChapterFrontmatter, chapterConfig, chapterConfigOf, chapterStyleOf, chapterStyleIdOf, openingPart, bookSettingsOf } from './defaults/index.js';
export { partPageAttr } from './pipeline/sections/parts.js';
export type { ExerciseWords, ResolvedExerciseStyle, ResolvedExerciseNumber, ResolvedExercisesConfig } from './defaults/index.js';
export type {
  ExerciseNumberShape,
  ExerciseNumberStyle,
  ExerciseInstructionStyle,
  ExerciseOptionLabels,
  ExerciseOptionsStyle,
  ExerciseBlankStyle,
  ExerciseTrueFalseStyle,
  ExerciseMatchStyle,
  ExerciseBankStyle,
  ExerciseAreaStyle,
  ExerciseGridStyle,
  ExerciseArithmeticStyle,
  ExerciseLevelStyle,
  ExerciseIcon,
  ExerciseAnswersStyle,
  ExerciseSolutionPlacement,
  ExerciseSolutionsConfig,
  ExerciseAssessmentConfig,
  ExerciseDigitalStyle,
  ExerciseShowSolution,
  ExerciseStyleConfig,
  ExercisesConfig,
  ChipUnderline,
  FigureStyle,
} from './types.js';
export { DEFAULT_PRINT_CONFIG, DEFAULT_PRINT_BLACK_CONFIG, DEFAULT_PRINT_PREFLIGHT_CONFIG, DEFAULT_RICH_BLACK, resolvePrintConfig, resolvePrintBlackConfig, resolvePrintPreflightConfig, resolvePrintInks, resolvePrintPlates, resolvePrintImageColor, stripPrintDefaults, profileInkLimit, resolveInkFinish, resolvePrintDieLine, DEFAULT_PRINT_DIE_LINE, OFFICE_PRINTER_MARGIN, resolveDieCutsConfig, stripDieCutsDefaults } from './defaults/index.js';
export { DEFAULT_CHECKS_CONFIG, DEFAULT_CONTENT_IN_CONFIG_CHECK, resolveChecksConfig, resolveContentInConfigCheck, stripChecksDefaults } from './defaults/index.js';
export { DEFAULT_CONTRAST_CONFIG, DEFAULT_CONTRAST_REVERSED_TEXT_CONFIG, CONTRAST_LEVELS, CONTRAST_MODES, resolveContrastConfig, resolveContrastReversedTextConfig, stripContrastDefaults } from './defaults/index.js';
export type { FolioPaperStock, KdpDeliveryRate, EpubDeliveryEstimate, EpubRoyaltyRow } from './defaults/index.js';
export { resolvePlaceholders, computeChapterTitles, computeChapterTitlesAtTop, computeChapterNumbers, computeChapterNumbersAtTop, collectPlaceholderNames, isKnownPlaceholder, isMetadataPlaceholder, computeChapterAttrs, computePartValues, blockLinesText, plainTitleText, metadataPlaceholderText } from './pipeline/pages/placeholders.js'; export * from './article/index.js';
export type { PlaceholderContext, PlaceholderResult, PlaceholderResolveOptions, ChapterTitlePageInfo, PartPageInfo, PageMarks, BlockLinesTextOptions } from './pipeline/pages/placeholders.js';
export { resolveDesignPlaceholders, allowedPlaceholdersFor, isAllowedPlaceholder, configUsesPlaceholder } from './design/placeholders.js';
export type { DesignPlaceholderContext, DesignContextKind, HeadingPlaceholderInfo } from './design/placeholders.js';
export { layoutDesignSlot } from './design/layout.js';
export { pathMarkerOutline, pathSvgData, markerSvgData, markerSvgElement, colorWithOpacity, quadToCubic, pathInkBox, pathHit, offsetPathBlock, translatedPathBlock, pathBlockColors, recolorPathBlock } from './design/pathBlock.js';
export type { PathMarkerOutline } from './design/pathBlock.js';
export { parseSvgPath, arcToCubics } from './design/svgPath.js';
export { pathBounds, flattenPath, mirrorPath, dieMetricsOf, dieShapePath, dieShapeInBox, leafOutline, leafSide, pageBeneath, parsePageList, buildDieCuts, seeThrough, traceDiePaths, dieCutPath2D, type DieCutMetrics, type DiePlacement, type SeeThroughLayer, type PathSink } from './dieCut/index.js';
export type { SvgPathParse } from './design/svgPath.js';
export { facingSide, CONNECTOR_ROUTINGS, CONNECTOR_CAPS, CONNECTOR_SIDES, DEFAULT_CONNECTOR_WIDTH, connectorPaintsOver } from './design/connector.js';
export type { ConnectorRect } from './design/connector.js';
export { boxOutline, outlineSubpath, borderPieces, shapePathBlocks, boxNeedsShape, boxStyleBorder, boxStyleRadii, boxStylePathBlocks, normalizeBoxStyle, SHAPE_SIDES, isCornerRadii, uniformRadius, cornerRadiiPx, borderSidesPx } from './design/boxShape.js';
export type { ShapeSide, ShapeVertex, ShapeOutline, ShapeTab, ShapeBorder } from './design/boxShape.js';
export type { DesignSlotLayout, LayoutContext, LayoutIssue, ResolvedPrimitive, ResolvedTextPrimitive, ResolvedRulePrimitive, ResolvedBoxPrimitive, ResolvedImagePrimitive, WrappedLine, DesignFrames } from './design/layout.js';
export { classifyPages } from './pipeline/pages/pageRoles.js';
export { migrateLegacyHeaderFooterConfig, isLegacyHeaderFooterSlot, resolveDesignSlot, stripDesignSlotDefaults, defaultTextOverflow, DEFAULT_BOX_ELEMENT } from './defaults/structure/headerFooter.js';
export type { DesignSlotKind } from './defaults/structure/headerFooter.js';
export type {
  PostextContent, BookChapterRange,
  LayoutContinuation,
  OutlineEntry, OutlineResource,
  HeadingStyleConfig,
  HeadingStyleSectionEnd,
  ResolvedHeadingStyleConfig,
  ResolvedHeadingStyleOverrides,
  SectionBodyStyleConfig,
  ResolvedSectionBodyStyleConfig,
  TocConfig,
  IndexConfig,
  IndexGroupsConfig,
  IndexGroupBy,
  ResolvedIndexConfig,
  OutlineIndexMark,
  TocLevelConfig, TocListConfig, TocListLabel, TocListCaption,
  TocLeaderFaceConfig,
  TocEntryStyleConfig,
  ResolvedTocConfig,
  ResolvedTocLevelConfig, ResolvedTocListConfig,
  ResolvedTocEntryStyleConfig,
  TocGroupsConfig,
  TocGroupHead,
  ResolvedTocGroupsConfig,
  DesignImageElement, DesignImageSlice, ResolvedDesignImageElement,
  DesignPathElement, ResolvedDesignPathElement, DesignPathGroupItem, DesignPathGroupElement, ResolvedDesignPathGroupElement,
  DesignCutElement, ResolvedDesignCut,
  HeadingCounters,
  ResourceNumberEntry,
  DocumentMetadata,
  PostextResource,
  ResourceType,
  ResourceKind,
  ResourceCounterFormat,
  ResourceCounterReset, NumberingConfig, NumberingScope,
  ResourceFloatPosition,
  ResourceFloatSpan,
  ResourceRotation,
  ResourcePlacement, ResourcePlateArea, ResourcePin,
  ResourceSafeArea,
  ResourceContour,
  ContourTrace,
  ResourceWrap,
  ResourceAnchor,
  ComicsConfig,
  ResolvedComicsConfig,
  ComicReadingDirection,
  ComicPanelBorderStyle,
  ComicPanelFit,
  PanelStyleConfig,
  NamedPanelStyleConfig,
  ResolvedPanelStyleConfig,
  ResolvedNamedPanelStyleConfig,
  LetteringConfig,
  ResolvedLetteringConfig,
  ComicBalloonShape,
  ComicBalloonTail,
  ComicBalloonPosition,
  BalloonStyleConfig,
  ResolvedBalloonStyleConfig,
  ComicCastMember,
  ComicViewerLeafConfig,
  Resource,
  TableCell,
  TableCellAlign,
  TableCellImage,
  TableCellVerticalAlign,
  TableCellPos,
  TableModel,
  PostextNote,
  PostextConfig, ChapterStyleConfig,
  ColorModel, ColorValue, ColorPaletteEntry, GradientStop, LinearGradientFill, RadialGradientFill, GradientFill, PaintFill, DesignBlendMode, DesignClip, DesignMask, DesignCompositing,
  DimensionUnit,
  Dimension,
  PageSizePreset,
  PageMargins,
  BaselineGridConfig,
  CutLinesConfig,
  PageConfig,
  ResolvedPageConfig,
  PageNumberFormat,
  PageNumberingConfig,
  ResolvedPageNumberingConfig,
  HeadingBreakParity,
  HeadingBreakBeforeConfig,
  ResolvedHeadingBreakBeforeConfig,
  LayoutType,
  WritingMode,
  PageBinding,
  ColumnRuleConfig,
  ColumnBalancingConfig,
  ClosingBoxLever,
  StretchAfterWideFloats,
  TrailingStep,
  ColumnHeadSpace,
  GridLinesLever,
  KeepWithNextSplit,
  ColonListRoom,
  CompositionRule,
  ParagraphContainerSpacing,
  ParagraphStylesInBoxes,
  ParagraphBodyField,
  EmphasisStyle,
  TashkilMode,
  LayoutConfig,
  ResolvedLayoutConfig,
  InlineResourceGap,
  BitmapResolution,
  FloatShrinkMode,
  FloatShrinkConfig,
  WrapSide,
  TextWrapConfig,
  ResolvedTextWrapConfig,
  TextAlign,
  HyphenationLocale,
  LocaleTag,
  DocumentDirection,
  DigitSystem,
  NumeralsSetting,
  HyphenationConfig,
  ResolvedHyphenationConfig, HyphenationLimits,
  BodyTextConfig,
  ResolvedBodyTextConfig,
  KashidaSetting,
  KashidaPatterns,
  ResolvedKashidaConfig,
  BlockquoteConfig,
  ResolvedBlockquoteConfig,
  VerseConfig,
  ResolvedVerseConfig,
  VerseTurnover,
  HeadingLevelConfig,
  ResolvedHeadingLevelConfig,
  HeadingsConfig,
  ResolvedHeadingsConfig,
  TableStyleConfig,
  ResolvedTableStyleConfig,
  NamedTableStyleConfig,
  ResolvedNamedTableStyleConfig,
  TableRules,
  TableSpanRules,
  TableContinuedFootRule,
  TableOverflow,
  TableTextTransform,
  CaptionStyleConfig,
  ResolvedCaptionStyleConfig,
  CaptionPosition,
  CaptionNoteStyleConfig,
  ResolvedCaptionNoteStyleConfig,
  DiagramStyleConfig,
  ResolvedDiagramStyleConfig,
  ScoreStyleConfig,
  ResolvedScoreStyleConfig, DiagramTypeName, DiagramInput, DiagramFill, DiagramFontConfig, DiagramNodeConfig, DiagramEdgeConfig, DiagramGroupConfig, DiagramNoteConfig, DiagramSpacingConfig, DiagramStyleLayer, DiagramClassConfig, DiagramThemeConfig, DiagramsConfig, ResolvedDiagramsConfig,
  NamedScoreStyleConfig,
  ResolvedNamedScoreStyleConfig,
  ScoreMusicFont,
  VideoSource,
  VideoPlayerOptions,
  ResolvedVideoPlayerOptions,
  ResourceVideo,
  ResourceVideoPoster,
  VideoOverlayPosition,
  VideoPlayMarkConfig,
  VideoQrConfig,
  VideoStyleConfig,
  ResolvedVideoPlayMarkConfig,
  ResolvedVideoQrConfig,
  ResolvedVideoStyleConfig,
  ParagraphStyleConfig,
  ResolvedParagraphStyleConfig,
  ParagraphTextTransform,
  TabStop,
  ParagraphDropCap,
  DropCapLeadIn,
  DropCapPunctuation,
  DropCapShortParagraph,
  TabStopAlign,
  TabStopPosition,
  CalloutStyleConfig,
  CalloutDesignConfig,
  ResolvedCalloutDesignConfig,
  CalloutFixedConfig,
  ResolvedCalloutStyleConfig,
  ChipStyleConfig,
  ResolvedChipStyleConfig, CharacterStyleConfig, CharacterStyleCase, ResolvedCharacterStyleConfig,
  MarkStyleConfig,
  MarkDecorationBreak, MarkLineConfig, MarkLinePosition, MarkLineStyle, ResolvedMarkLineConfig,
  ResolvedMarkStyleConfig,
  CalloutSpan,
  CalloutSideAtColumnEnd,
  CalloutPlacement,
  CalloutWidth,
  CalloutStripeSide,
  CalloutIconKind,
  CalloutIconAlign,
  CalloutIconPosition,
  CalloutIconCornerSide,
  CalloutLabelConfig,
  CalloutLabelIconConfig,
  CalloutLabelIconKind,
  CalloutIconShape,
  IconTint,
  CalloutTextTransform,
  CalloutMarkerTextAlign,
  CalloutBorderConfig,
  CalloutPaddingConfig,
  CalloutStripeConfig,
  CalloutIconConfig,
  CalloutMarkerConfig,
  CalloutMarkerRuleConfig,
  CalloutTitleStyleConfig,
  CalloutBodyStyleConfig,
  CalloutListStyleConfig,
  PartsConfig,
  PartsBreakBeforeConfig,
  PartsBreakAfterConfig,
  PartsBodyStyleConfig,
  ResolvedPartsConfig,
  ResolvedPartsBreakBeforeConfig,
  ResolvedPartsBreakAfterConfig,
  ResolvedPartsBodyStyleConfig,
  HeadingTextTransform,
  UnorderedListLevelConfig,
  ResolvedUnorderedListLevelConfig,
  UnorderedListsConfig,
  ResolvedUnorderedListsConfig,
  OrderedListLevelConfig,
  ResolvedOrderedListLevelConfig,
  OrderedListsConfig,
  ResolvedOrderedListsConfig,
  OrderedListNumberWidth,
  OrderedListNumberAlign,
  OrderedListNumberFormat,
  SyncIndicatorConfig,
  DebugConfig,
  ResolvedDebugConfig,
  FitMarksMode,
  WarningsToggleConfig,
  ResolvedWarningsToggleConfig,
  CanvasViewerConfig,
  ResolvedCanvasViewerConfig,
  HtmlViewerConfig,
  HtmlViewerOverrides,
  ResolvedHtmlViewerConfig,
  MathConfig,
  ResolvedMathConfig, MathOutputMode, MathSpeechConfig,
  FootnotesConfig,
  ResolvedFootnotesConfig,
  LineNumbersConfig,
  ResolvedLineNumbersConfig,
  CodeStyleConfig,
  ResolvedCodeStyleConfig,
  InlineCodeStyleConfig,
  ResolvedInlineCodeStyleConfig,
  CodeTokenKind,
  CodeTokenStyle,
  CodeOverflow, CodeCalloutsConfig, CodeCalloutListConfig, ResolvedCodeCalloutsConfig, CodeCalloutGlyph, CodeCalloutsShow,
  LineNumbersCount,
  LineNumbersRestart,
  LineNumbersPosition,
  LineNumbersMultiColumn,
  CrossRefsConfig,
  ResolvedCrossRefsConfig,
  CitationsConfig,
  ResolvedCitationsConfig, LinksConfig, ResolvedLinksConfig, MarkdownConfig, MarkdownCompat, MarkdownFigurePlacement, TypographyConfig, QuotesSetting, QuotePairsConfig, QuoteSpacing, ResolvedQuotePairs, ResolvedTypographyConfig, ConditionsConfig, ConditionAxisConfig, ConditionValues, ConditionOutput, VariablesConfig, VariableByAxis, ResolvedConditionsConfig, GlossaryConfig, GlossaryEntry, GlossaryEntryKind, GlossaryFirstUseConfig, GlossaryFirstUseForm, GlossaryListConfig, GlossaryMarginConfig, GlossaryMarginUse, GlossaryMarginSide, GlossaryMarginFallback, ResolvedGlossaryMarginConfig, GlossaryChecksConfig, ResolvedGlossaryChecksConfig, ResolvedGlossaryConfig, GlossaryCarry, GlossaryUseMark, SectionBreakConfig, SectionBreakDesign, ResolvedSectionBreakConfig, LinkPrintMode, LinkNoteContent, LinkQrConfig, ResolvedLinkQrConfig, LinkStyleConfig, ResolvedLinkStyleConfig, LinkStyleOutput, LinkUnderline,
  CjkConfig,
  CjkRegion,
  CjkLineBreak,
  CjkPunctuationWidth,
  CjkHangingPunctuation,
  CjkWordBreak,
  CjkLatinSpacingEdge,
  CjkGridConfig,
  CjkEmphasis,
  CjkBookTitleMark,
  CjkBracketPair,
  CjkEmphasisMarkConfig,
  CjkEmphasisMarkStyle,
  ResolvedCjkEmphasisMarkConfig,
  CjkRubyPosition,
  CjkRubyConfig,
  CjkRubyOverhang,
  CjkRubyAlign,
  CjkWarichuConfig,
  CjkKuntenConfig,
  CjkKuntenPlacement,
  ResolvedCjkConfig,
  ResolvedCjkGridConfig,
  ResolvedCjkRubyConfig,
  ResolvedCjkWarichuConfig,
  ResolvedCjkKuntenConfig,
  FootnotePlacement,
  FootnoteNumbering,
  FootnoteNumberFormat,
  FootnoteMarkerPosition,
  FootnoteSeparatorConfig,
  PdfColorSpace,
  PdfGenerationConfig, PdfFormsConfig, PdfFormFieldFont, PdfConformance, PdfArchiveConfig, PdfArchiveAttachment, PdfFormulaMathML, ResolvedPdfArchiveConfig,
  ResolvedPdfGenerationConfig, EpubGenerationConfig, EpubImagesConfig, EpubDeliveryConfig, KdpMarketplace, ResolvedEpubGenerationConfig, BrailleConfig, BrailleCode, BrailleGrade, BrailleMathCode, ResolvedBrailleConfig,
  PdfXStandard,
  PrintRenderingIntent,
  CmykPercent, SpotColor, ResolvedSpotColor, InkFinish, InkFinishKind, InkSheen, PrintDieLineConfig, ResolvedPrintDieLineConfig,
  DieShape, DieCutPlacement, DieCutsConfig, ResolvedDieShape, ResolvedDieCutsConfig,
  PrintBlackConfig,
  ResolvedPrintBlackConfig, PrintInk, ResolvedPrintInk, PrintPlatesConfig, ResolvedPrintPlatesConfig, PrintImageColorConfig, ResolvedPrintImageColorConfig,
  PrintPreflightConfig,
  ResolvedPrintPreflightConfig,
  CustomOutputProfile,
  PrintConfig,
  ResolvedPrintConfig,
  ContrastLevel,
  ContrastMode,
  ContrastReversedTextConfig,
  ResolvedContrastReversedTextConfig,
  ContrastConfig,
  ContrastAllowEntry,
  ResolvedContrastConfig,
  ChecksConfig,
  ResolvedChecksConfig,
  ContentInConfigCheckConfig,
  ResolvedContentInConfigCheckConfig,
  FolioConfig,
  FolioPaperConfig,
  FolioBindingConfig,
  FolioSurfaceConfig,
  FolioLightingConfig,
  ResolvedFolioConfig,
  FolioPaperType,
  FolioPaperFinish,
  FolioPaperTexture,
  FolioBindingType,
  FolioCoverMaterial,
  FolioCoverSource,
  FolioSurfaceType,
  FolioEnvironment,
  CustomFontFormat,
  CustomFontStyle,
  CustomFontVariant,
  CustomFontFamily, FontVariationFamily,
  PageParity,
  PageRole,
  PageRoleFilter,
  HeaderFooterHAlign,
  HeaderFooterTextElement,
  HeaderFooterRuleElement,
  HeaderFooterElement,
  HeaderFooterSlot,
  ResolvedHeaderFooterTextElement,
  ResolvedHeaderFooterRuleElement,
  ResolvedHeaderFooterElement,
  ResolvedHeaderFooterSlot,
  HAlign,
  DesignTextAlign,
  VAlign,
  AnchorEdge,
  ElementAnchor,
  ElementPlacement,
  ElementSize,
  ElementSizeTo,
  SidePosition,
  ElementBoxStyle,
  CornerRadius,
  BorderSide,
  BorderSides,
  BoxSideName,
  TextOverflow,
  DesignTextStroke,
  TextDotsStyle,
  DesignTextRepeat,
  DesignTextElement,
  DesignRuleElement,
  DesignBoxElement,
  DesignConnectorElement,
  ConnectorEnd,
  LineCap,
  LeaderStyle,
  PlacedDesignElement,
  ResolvedPlacedDesignElement,
  ResolvedDesignConnectorElement,
  DesignElement,
  DesignSlot,
  ResolvedDesignTextElement,
  ResolvedDesignRuleElement,
  ResolvedDesignBoxElement,
  ResolvedDesignElement,
  ResolvedDesignSlot,
  LegacyHeaderFooterTextElement,
  LegacyHeaderFooterRuleElement,
  LegacyHeaderFooterElement,
  LegacyHeaderFooterSlot,
  HeadingSpan,
  HeadingNumberPosition,
  HeadingAdvancedDesignConfig,
  ResolvedHeadingAdvancedDesignConfig,
} from './types.js';
export type {
  BoundingBox,
  ResolvedConfig,
  VDTBlockType,
  VDTLineSegment,
  VDTInlineIcon,
  VDTSegmentMarks,
  VDTAnnotationRun,
  VDTRuby,
  VDTKunten,
  VDTWarichu,
  VDTLineMark,
  VDTLineHighlight, VDTLinkUnderline,
  VDTSegmentMark, VDTSegmentStrike, VDTChipStrike, VDTSegmentCharStyle,
  VDTChip,
  VDTSwatch,
  VDTChipRun,
  VDTLine, VDTLineQr,
  VDTAnchor,
  VDTCarriedOutlineEntry,
  VDTBlock,
  VDTColumn,
  VDTExclusion,
  VDTExclusionContour,
  VDTContourSpan,
  VDTColumnRule,
  VDTFootnoteArea,
  VDTPage,
  VDTDocument,
  VDTHeaderFooterSlot,
  VDTHeaderFooterBlock,
  VDTHeaderFooterTextBlock,
  VDTRuleBlock,
  VDTDesignSlot,
  VDTDesignSlotKind,
  VDTDesignBlock,
  VDTDesignTextBlock,
  VDTDesignTextLine,
  VDTDesignTextRun,
  VDTDesignTextStroke,
  VDTTextDots,
  VDTDesignRuleBlock,
  VDTDesignBoxBlock,
  VDTDesignImageBlock, VDTImageSlicePatch,
  VDTDesignPathBlock, VDTDesignPathGroupItem, VDTDesignPathGroupBlock, VDTPathCommand, VDTPathStroke, VDTPathMarker, VDTDesignBoxStyle, VDTDesignCompositing,
  ResolvedResourceBlock,
  VDTResourceVideo,
  VDTVideoPlayMark,
  VDTVideoQr,
  ResolvedCalloutBlock,
  VDTCaptionBar,
  VDTBalancing,
  VDTGridBalancing,
  BalanceLever,
  LayoutWarning,
  ConfigWarning,
  PageTemplateWarningKind,
  CalloutOverflowWarning,
  ContentWarning,
  MissingImageWarning,
  SvgFontUnavailableWarning,
  SvgFontsTooLargeWarning,
  SvgPictureFontWarning,
  RenderWarning,
  VDTResourceTableCell,
  VDTResourceTableCellImage,
  VDTResourceTableLayout,
  VDTTableStroke,
  RoundedOutline,
  VDTResourceRotation,
  VDTFlowFrame,
  VDTVerticalFlowFrame,
  VDTMirroredFlowFrame,
  TableCellFillRects,
  VDTPoint,
  VDTComicArt,
  VDTComicPanel,
  VDTComicSplitter,
  VDTComicBalloon,
  VDTComicPage,
  VDTDieCut,
  VDTTechnicalPlate,
  VDTComposedPage,
  VDTFrame,
  VDTFigureLabel,
  VDTFigureLabelLayout,
  VDTFigureLabelLeader,
  ReflowEvent,
  ReflowEventKind,
  FrameOverflowProposal,
  FrameCoverProposal,
  FrameOutsideProposal,
  FrameFitStep,
  VDTStripCaption,
  VDTDropCap,
} from './vdt.js';
export { resourceBlockToPage, resourceBlockToLocal, resourceBlockRectToPage, tableFrameOutline, tableCellFill, tableCellFillRects } from './vdt.js';
export { flowToPage, pageToFlow, flowRectToPage, pageRectToFlow, pageIsVertical, pageIsMirrored, verticalFlowOf, lineTextAlign, leaderRuleGeometry, DEFAULT_CENTRAL_BASELINE, pageHeadingBlocks, encodeCompactVdt, decodeCompactVdt, decodeCompactValue, verifyCompactVdt, inspectCompactVdt, type CompactVdtInfo } from './vdt.js';
export { nativeDocument } from './vdt/native.js';
export { missingAbilities, NativeLayout, nativeObstacle } from './vdt/nativeLayout.js';
export type { NativeBuild } from './vdt/nativeLayout.js';
export { verticalOrientation, verticalRuns, uaxVerticalOrientation, isVerticalCell, verticalCellEms, CORNER_OFFSET_EM, uprightDigitRuns, forcedVerticalRuns, segmentOrientation } from './writing/writingMode.js';
export { graphemesOf, cutsBetweenGraphemes } from './measure/graphemes.js'; /* Thai, Lao, Khmer and Myanmar line breaks from ICU's word lists (#2015): */ export { loadWordLists, loadContentWordLists, contentNeedsWordLists, wordListReady, wordListNotices, wordListBreaks, hasWordListScript, wordListScriptsIn, WORD_LIST_SCRIPTS, type WordListScript } from './measure/wordLists/index.js';
// The box of a task-list item, drawn by the renderers (#765,
// `VDTBlock.bulletBox`).
export { TASK_BOX_SIDE_EM, TASK_BOX_TICK, taskBoxSize, taskBoxTick, taskBoxText, taskBoxSvgBody } from './paint/taskBox.js';
// A word with no letter shaped in the script of its context (#725): the
// mark a renderer sets it beside (`VDTLineSegment.scriptContext`).
export { scriptContextUntracked, scriptMark, withScriptMark } from './measure/script.js';
export { setMeasureLanguage, getMeasureLanguage, withMeasureLanguage } from './measure/canvas.js';
export type { ScriptContext } from './measure/script.js';
export type { VerticalGlyph, VerticalOrientationKind, VerticalRun, UaxVerticalOrientation, UprightDigits, ForcedOrientation } from './writing/writingMode.js';
export {
  bidiClassOf, isRtlScriptChar, needsBidi, mirroredChar, mirroredCodePoint, joiningTypeOf, hasJoiningScript, joinsWithNext,
  joinsLetters, resolveParagraph, resolveSpans, spanIsolates, lineLevels, visualOrder, lineVisualOrder, lineRuns, markerRuns, markerSetText, arabicMarkNeeded, BIDI_CLASS_NAMES,
} from './writing/bidi.js';
export type { BidiClass, BaseDirection, BidiParagraph, BidiIsolate, BidiOptions, BidiRun, JoiningType, MarkerRun } from './writing/bidi.js';
export { computeColumnEdges } from './pipeline/resources/resourceLayout/tableSlices.js';
export { findAnnotations } from './parse/annotations.js';
export type { FoundAnnotation, AnnotationName } from './parse/annotations.js';
export type { ContentBlock, ContentBlockType, DirectiveAttrs, VerseInfo, VerseStanza, VerseLineInfo, DirectiveName, ContainerName, RefCase, InlineSpan, InlineIcon, InlineLink, TextSpan, MathSpan, MathMeta, ListKind, ParseIssue, ParseIssueKind, UnclosedMathIssue, UnclosedContainerIssue, UnclosedCodeBlockIssue, CodeBlockInfo, ParseOptions, TocBlockInfo, IndexBlockInfo, IndexMark, ChipBox, SwatchShape, SwatchBox, EmphasisMark, InlineRuby, InlineWarichu, InlineDirection, InlineSideline, InlineKunten, FormFieldSpec, FormFieldCalcOp, FormFieldCalc, FormFieldCalcCall, FormFieldCalcArg, FormNumberOptions, FormNumberStyle } from './parse/index.js';
export { parseMarkdownWithIssues, MATH_PLACEHOLDER, SWATCH_PLACEHOLDER, CHIP_PLACEHOLDER, KNOWN_DIRECTIVES, KNOWN_CONTAINERS, spaceDirectiveLines, MAX_SPACE_LINES, formatFieldNumber, formNumberStyle, formOptionsOf, numberFieldText } from './parse/index.js';
// Composed pages in the document (#854): each `::::page` fence's content by
// slot, and the slot checks the content warnings run.
export { composedPages } from './composed/document.js';
export type { ParsedComposedPage, HeadingTake } from './composed/document.js';
export { checkComposedSlots, checkFrameLookNames } from './composed/slotChecks.js';
export type { ComposedSlotWarning } from './composed/slotChecks.js';
export type { ComposedPageFence, BlockSlot, FigureInfo, FigureLabel, FigureWord, FigureWordKind } from './parse/index.js';
export { computeSourceMap, parseInlineSnippetSpans, mapInlineSnippet, orientationMarkAt, underlineRanges, contentHasMath, resourceHasMath, type InlineFormatOptions } from './parse/index.js';
export type { OrientationMark, InlineSnippetMapping } from './parse/index.js';
export { buildPageLabels, collectPageLabelRuns, formatNumeral, documentNumeralStyle, parseNumberFormat, chineseInformalStyle, hanInformalStyle, EAST_ASIAN_NUMERAL_STYLES, ARABIC_NUMERAL_STYLES, CYRILLIC_NUMERAL_STYLES } from './numerals/numbering.js';
export type { NumeralStyle, NumberFormatStyle, EastAsianNumeralStyle, ArabicNumeralStyle, CyrillicNumeralStyle, PageNumberSegment, PageLabelInfo, PageLabelRun } from './numerals/numbering.js';
export { withDigits, asciiDigits } from './numerals/arabicNumerals.js';
export { parseChineseNumeral } from './numerals/chineseNumerals.js';
// Composed pages (#846): page templates and label styles (#853).
export {
  DEFAULT_FRAME, DEFAULT_FRAME_FIT, DEFAULT_FRAME_GROUP, DEFAULT_PAGE_TEMPLATE, DEFAULT_LABEL_STYLE,
  resolvePageTemplate, normalizeFrame, normalizeFrameSize, templateChain, resolveLabelStyles,
  stripPageTemplatesDefaults, stripLabelStylesDefaults, isModuleTemplate,
} from './composed/templates.js';
// Modules (#1062): templates a page stacks in its modules group.
export { expandModules, moduleScoped, modulesGroupRoot } from './composed/modules.js';
export type { PageTemplateSource } from './composed/templates.js';
export { validatePageTemplates } from './composed/validate.js';
export type { ValidatePageTemplatesOptions } from './composed/validate.js';
// Composed pages laid out (#855): the frames of a page and how backends paint them.
export { altWithLabels, labelPlainText, withIconAlts } from './composed/labelText.js';
// Inline symbols in labels and captions (#1058): their boxes and what the painters need.
export { ICON_CAP_EM, iconLineDash, inlineIconBox, measureInlineIcon, resourceBlockIcons } from './measure/inlineIcon.js';
export { hasSwatchShape, swatchGeometry, type SwatchGeometry } from './paint/swatchShape.js';
export {
  figureLabelBounds,
  figureLabelLeaderPath,
  figureLabelLeaderPaths,
  figureAnchorPointOnPage,
  figureLabelMatrix,
  figureLabelReading,
  figureLabelLineReading,
  hangLegendSymbols,
  labelPlateBox,
  labelGlyphAt,
  labelPlace,
  layOutFigureLabels,
  pictureToBody,
  resolveLabelLook,
  undrawnLabels,
  unmirrorLabelLayout,
  labelLayoutOnSheet,
  type LabelLook,
  type LabelMatrix,
} from './composed/labels.js';
export { comicFramePaintOrder, comicHoldsText, comicPaintsUnderText, composedFrameBlockIds, composedPaintOrder, composedReadingOrder, composedSheetClip, composedSheetClipOnSheet, decorationOver, decorationUnder, paintsOverFrames, frameMatrix, framePageRect, frameClips, frameBounds, frameContentRect, frameOfBlock } from './composed/paint.js';
// The boxes of a template's frames before content is poured (#863: Sandbox thumbnails and editor).
export { templateFrameRects } from './composed/geometry.js';
export type { ComposedPaintItem, ComposedPaintPart } from './composed/paint.js';
// Groups and the reflow log (#856): how frames negotiate space, and what the
// layout changed from the template's drawing, in data and in words.
export { layoutGroup, composedOrder } from './composed/groups.js';
export type { GroupItem, GroupLayoutInput, ComposedStep } from './composed/groups.js';
export { composedReflowLog, describeReflowEvent, describeFitStep, describeFrameOverflowProposal, describeFrameCoverProposal, describeFrameOutsideProposal, reflowEvents } from './composed/reflowLog.js';
export type { ComposedPageReflow, FrameMotion } from './composed/reflowLog.js';
// Where a template's frames stand (#855), for hosts that draw a template
// without laying a page out (the Sandbox's template thumbnails, #864).
export { frameOrder, framePlaceable, groupPlaceable, placeBox as placeFrameBox, unionRect as frameUnionRect } from './composed/geometry.js';
export type { FrameAreas, FrameGeometryContext, Rect as FrameRect } from './composed/geometry.js';
export { growMembers } from './composed/grow.js';
export type { GrowMembers } from './composed/grow.js';
// The source map of a laid-out document and the stable ids of a composed
// page's elements (#857).
export { sourceAt, elementsForSource, findElement } from './composed/sourceMap.js';
export type { SourceRef, SourceLevel, SourceElement, SourceMapOptions, SourceMatch } from './composed/sourceMap.js';
export { composedPageElementId, frameElementId, groupElementId, labelElementId, designElementId } from './composed/ids.js';
export { composedPagePaintKey } from './composed/pageMemo.js';
// A story that jumps into a page of a later chapter (#943).
export type { StoryJump, CarriedNumber, CarriedNote } from './composed/carryTypes.js';
export type {
  FrameSize, FrameGridCell, FrameFitConfig, FrameOverflowConfig, FrameRulesConfig, FrameLook, FrameLookEntry, FrameConfig, FrameGroupConfig, FrameRepeatConfig, ComposedModuleUse, ResolvedModule, ModuleWidth,
  PageTemplateGrid, PageTemplatePageConfig, DecorationRemoval, TemplateDecoration, PageTemplatePatch, PageTemplate, LabelStyle, ComposedPagesConfigKeys,
  PageSide, ResolvePageTemplateOptions, ResolvedFrameFit, ResolvedFrame, ResolvedFrameGroup,
  ResolvedPageTemplate, ResolvedLabelStyle,
} from './composed/types.js';
export { collectConfigWarnings, contentInConfigRule, designTextLiteral } from './checks/configWarnings.js';
export type { DesignTextVerdict } from './checks/configWarnings.js';
export type { ConfigWarningOptions } from './checks/configWarnings.js';
export { configDesignSlots } from './design/slots.js';
// Decoration drawn when the page fence says so (#1087).
export { fenceSetsAttribute, fenceConditionMet, fenceConditionUses, fenceConditionsNeverMet, fenceAttributesSet, FENCE_CONDITION_SLOTS, attrPlaceholderUses, attrPlaceholdersNeverSet, markdownAttributesSet } from './design/fenceCondition.js';
export type { AttrPlaceholderUse } from './design/fenceCondition.js';
export type { FenceConditionUse } from './design/fenceCondition.js';
export { parseDirectiveAttrs } from './parse/attrs.js';
// «Move the text to the Markdown» (#874): page designs held in heading
// styles become page templates, their text `::::page` fences.
export { moveTextToMarkdown } from './migrate/textToMarkdown.js';
export type { TextMigrationChapter, TextMigrationInput, TextMigrationOptions, TextMigrationResult, TextMigrationReport, MigratedPage, ContentInConfigCount } from './migrate/textToMarkdown.js';
export type { ConfigDesignSlot, ConfigDesignSlotKind } from './design/slots.js';
export type { MathRender, MathPath, MathText, MathViewBox } from './math/types.js';
export { initMathEngine, isMathReady, onMathReady, renderMath, placeholderRender, clearMathCache, texToMathML, mathMLOf, clearMathMLCache, expandMathMacros, mathMLToTex, applyMathMLInput, hasMathMLInput, type MathMLToTexResult, type MathMLInputIssue, type MathMLInputResult, initMathSpeech, isMathSpeechReady, mathSpeech, mathSpeechError, mathBraille, mathSpeechLocale, MATH_SPEECH_LOCALES, mathAccessOf, mathAltText, mathMarkup, prepareMathAccess, HIDDEN_MATH_STYLE, type MathMLResult, type MathMacros, type MathSpeechStyle, type MathBrailleCode, type MathAccess } from './math/index.js'; export { renderDiagram, clearDiagramCache, parseMermaid, parseDiagram, DIAGRAM_FORMATS, DIAGRAM_FORMAT_NAMES, describeDiagram, markdownHasDiagram, DIAGRAM_LANGUAGES, BUILTIN_THEME_IDS as DIAGRAM_THEME_IDS, MERMAID_THEME_NAMES, MERMAID_TYPES, MERMAID_OTHER_TYPES, diagramBookOf, diagramLookOf, renderDiagramFor, diagramSizeProblems, diagramSlotsOf, diagramFencesOf, standaloneInputOfAttrs, standaloneInputOfResource, type DiagramFenceFound, type DiagramProblem, type DiagramWidthContext, type DiagramProblemReport, type StandaloneDiagram, type StandaloneDiagramInput, type StandaloneDiagramOptions, readNudgeAttr, writeNudgeAttr, type DiagramNodeBox, type DiagramNudge, type DiagramFormat, type DiagramRenderOptions, type DiagramBook, type DiagramRender, type DiagramWarning, type DiagramPaintStyle } from './diagrams/index.js';
export type { ScoreFormat, ScoreItem, ScoreRender, ScoreRenderOptions, ScoreSystem } from './music/types.js';
export { initMusicEngine, isMusicReady, onMusicReady, renderScore, clearMusicCache, markdownHasScore, contentHasScore, scoreFormatOfFile, SCORE_LANGUAGES, SCORE_FILE_FORMATS } from './music/index.js';
// Start the WASM engine before the first synchronous browser layout or
// language query. The 2.x distribution shares it across these APIs.
export { activeEngineKind, initLineBreaker, setNativeThreads, useWasmLineBreaker, type EngineKind } from './knuthPlass/index.js';
export { applySingleInkToSvg } from './svg/singleInk.js';
// The document's fonts inside SVG pictures (#630).
export { svgFontRequests, svgDeclaredFontFamilies, inlineSvgFonts, inlineSvgFontsSync, inlineSvgFontsDetailed, inlineSvgFontsDetailedSync, chainSvgFontProviders, injectSvgStyle, fontFaceRule, sniffFontFormat, parseFontFamilyList, isFontFaceOnlyStyleSheet, DEFAULT_SVG_FONT_MAX_BYTES } from './svg/fonts.js';
export type { SvgFontRequest, SvgFontProvider, SvgFontSyncProvider, SvgFontProviderRequest, SvgFontStyle, SvgFontFormat, SvgFontStatus, SvgFontFaceReport, SvgFontWarning, InlineSvgFontsOptions, SvgFontInlining } from './svg/fonts.js';
export { registerFontBytes, registerFontUrl, unregisterFontFamily, clearRegisteredFonts, registeredFontGeneration, registeredFontProvider, registeredFontSyncProvider, parseUnicodeRange, registeredFontFiles } from './svg/fontRegistry.js';
export type { RegisterFontOptions, RegisteredFontProviderOptions, RegisteredFontFile } from './svg/fontRegistry.js';
// Faces loaded before layout, measurements dropped when they change, and
// configs checked for changes made in place (#629).
export { prepareFonts, withLoadedFonts, fontSampleText, configFontFaces } from './fonts/prepare.js';
export type { PrepareFontsOptions, LoadedFontsOptions, FontReport, FontResolver, FontResolverAnswer, FontResolveRequest, FontFile, FontFileSource, BuiltDocuments } from './fonts/prepare.js';
export { buildDocumentWithFonts } from './fonts/buildWithFonts.js';
export type { BuildDocumentWithFontsOptions } from './fonts/buildWithFonts.js';
export { watchFonts, onFontsChanged, syncFontSet } from './fonts/fontSet.js';
export type { FontsChangedListener } from './fonts/fontSet.js';
export { documentFontFaces, documentFontFacePlaces, type FontFacePlace, documentFontFamilies, fontFallbacks, defaultFontSet, cssWeightOrder, cssWeightOrderOf } from './fonts/faces.js';
export type { FontFaceLike, FontFaceSetLike, FontFallback, FontFallbackReason, FontFallbackOptions, FontFaceRequest } from './fonts/faces.js';
export { exportStandInOf, fontFallbackOf, fontFallbackFamilies, hasOwnStyle } from './fonts/fallback.js';
// Characters a face lacks, drawn from another face (#1105).
export { glyphFallbackPlaces, type GlyphFallbackPlace } from './fonts/glyphPlaces.js';
export { glyphFallbacks, documentFontTexts, registerFontCoverage, forgetFontCoverage, installGlyphProbe, GLYPH_PROBE_FAMILY, GLYPH_FALLBACK_LISTED, type GlyphFallback, type GlyphFallbackOptions } from './fonts/glyphFallback.js';
export { sfntCodePointRanges } from './fonts/cmap.js';
export { FIGURE_STYLES, isFigureStyle, figureFeatures, withFigureStyle, featureFamily, featureFamilyParts, isFeatureFamily, baseFontFamily, fontFeatureSettings, fontVariantNumeric, fontVariationSettings, writeFeatureFamily, setFigureStyleFamilies } from './fonts/figureStyle.js';
export type { FigureFeature, FeatureFamilyParts, FontAxisValue } from './fonts/figureStyle.js'; /* variable fonts (#2015): */ export { withFontVariations, variationFamilyOf, noteFontInstances, knowsFontInstance, familyAxes, familyVariationSettings, familyFaceSettings } from './fonts/variationFamilies.js';
export { freezeFontFeatures } from './fonts/freezeFeatures.js';
export { addFeatureFaces, declareFeatureFaces, rememberFaceSource } from './fonts/featureFaces.js';
export type { FaceSource } from './fonts/featureFaces.js';
export type { CodePointRanges } from './fonts/cmap.js';
export { evictFontFamilies } from './measure/font.js';
export { measurementGeneration } from './measure/canvas.js';
export { parseFontString, fontStringFamilies } from './measure/fontString.js';
export { invalidateConfig } from './pipeline/config.js';
export { stableStringify, stableHash, hashString, hashStringWide } from './util/stableHash.js';
export { registerSvgImage, prepareSvgMarkup, decodeSvgImage } from './svg/image.js';
export type { RegisterSvgImageOptions, PrepareSvgOptions } from './svg/image.js';
export * from './designs/index.js'; // Designs (#1523): the parts of a book's design, saved, applied and taken back.
// `.postext` bundles. The `postext/bundle` subpath carries the same API plus
// the low-level manifest helpers.
export { openBundle, createBundle, createDesignBundle, openDesignBundle, buildBundle, buildBundleParallel, layOutChapter, createBundleLayoutCache, loadBundleFonts, registerBundleImages, bundleImageUrl, bundleVideoUrl, bundleResourceBytes, bundlePreviewBytes, bundleFontProvider, bundleSvgFontProvider, svgInlinesFonts, readBundle, traceBundleContours, planBundle, resolveBundleFiles, openBundleZip, zipBundle, isBundleManifest, pickBundleMeta, POSTEXT_EXTENSION } from './bundle/index.js';
export type { PostextBundle, OpenBundleOptions, CreateBundleInput, DesignBundleInput, OpenedDesign, OpenDesignOptions, BundleDesignSpec, CreateBundleLocale, CreatedBundle, BundleFileData, BuildBundleParallelOptions, ChapterLayoutJob, ChapterLayoutContext, ChapterPageHint, ChapterRecord, BuildBundleOptions, BundleLayoutCache, BundleLayoutStats, BundleSource, BundleFontProviderOptions, BundleFontRequest, LoadBundleFontsOptions, BundleImageOptions, BundleManifest, BundleManifestV1, BundleManifestV2, BundleStart, BundleChapter, BundleFontFile, ReadBundleOptions, ReadBundleResult, ZipBundleOptions } from './bundle/index.js';
// Citations (#267–#272): the engine registry and the data model a citation
// processor (`postext-citeproc`) implements.
export { registerCitationEngine, citationEngine, setCitationEngineLoader, ensureCitationEngine, mayNeedCitations } from './citations/registry.js';
export { bookCitationContexts, citationSourceOf, citationContextKey, needsCitationContext, type CitationContext, type CitationSource } from './citations/context.js';
export { createCslProcessor } from './citations/csl.js';
export { parseLocator } from './parse/citations.js';
export { parseBibtex, latexToText, type BibtexIssue } from './citations/bibtex.js';
export { processCitations, citationLocale, defaultBibliographyTitle, type ProcessedCitations } from './pipeline/references/citations.js';
export type {
  CslItem,
  CslName,
  CslDate,
  CitationItemInput,
  CitationClusterInput,
  FormattedCitation,
  BibliographyEntryOutput,
  BibliographyOutput,
  CitationStyleInfo,
  CitationProcessor,
  CitationProcessorOptions,
  CitationEngine,
} from './citations/types.js';
export { configFontFamilies, configFeatureFamilies, collectFontUsage, hasLatinEmphasis, STANDARD_FONT_VARIANTS } from './fonts/usage.js';
export type { FontContentText, FontUsageDocument, FontVariantUse } from './fonts/usage.js';
// The effective configuration and its sections (#2428); the JSON Schema is
// postext/schema's.
export { CONFIG_SECTIONS, effectiveConfig, type ConfigSection, type EffectiveConfigOptions } from './schema/effective.js';
