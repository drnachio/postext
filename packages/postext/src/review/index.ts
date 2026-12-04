// postext/review (#1757): what a host offers a person to review and accept,
// as pure functions of a configuration (and the chapters' Markdown): the
// defaults a Chinese, Japanese or Arabic book is usually set with, and the
// box styles that look alike, merged into the one kept. The Sandbox's
// Writing system and Frame styles sections, and its agent tools, read the
// same answers.

// Language defaults: each row with its value now, the one it would take,
// and whether it is required or customised; `config` with the rows applied.
export * from './languages/chineseDefaults.js';
export * from './languages/japaneseDefaults.js';
export * from './languages/arabicDefaults.js';
export { undoDefaults, type DefaultsUndo } from './languages/defaultsReview.js';
export { documentDirection, documentComicDirection, documentDigits, documentLanguage } from './languages/documentDirection.js';

// Box styles: the library (each style, where it is used, the merges it
// suggests) and the merge, in one call or as its plan.
export { mergeFrameStyles, type MergeFrameStylesOptions, type MergeFrameStylesResult } from './frameStyles/mergeFrameStyles.js';
export { frameStyleLibrary, resolveBookStyles, bookCompareOptions, styleLocale, type FrameStyleLibrary } from './frameStyles/library.js';
export { mergeSuggestions, styleKinds, styleDiff, styleFields, countFields, differingGroups, stylesAfterMerging, parseHex, POSITION_FIELDS, type CompareOptions, type MergeSuggestion, type StyleKind, type StyleLeaf } from './frameStyles/styleCompare.js';
export { planMerges, planMerge, planRename, placesToKeep, rewrittenTexts, type MergeGroup, type StyleRewritePlan, type ChapterRewrite, type FrameRewrite } from './frameStyles/styleMerge.js';
export { styleUsage, type StyleUsage, type UsageChapter, type ChapterFences, type FrameUse, type ChapterPages } from './frameStyles/styleUsage.js';
export { calloutFences, retypeCalloutChanges, type CalloutFence } from './frameStyles/calloutFences.js';
export { reboxExercises, planExerciseStyleRename, type ExerciseStyleRenamePlan } from './frameStyles/exerciseRefs.js';

// The edits a rewrite makes to a chapter, and the page-template fences.
export { applyTextChanges, changesApply, minimalChange, invertTextChanges, shiftTextChanges, type TextChange } from './text/textChanges.js';
export { templateFences, pageFenceIds, pageFenceAttributes, fenceAttributeName, countTemplatePages, fenceTemplateChange, renameTemplateChanges, renameSlotChanges, type TemplateFence, type FenceAttributeName } from './text/templateUsage.js';
