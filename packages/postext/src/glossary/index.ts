// Glossaries, abbreviations and symbols (#1961).

export { applyGlossaryUses, hasGlossaryUses, useText, GLOSSARY_INDEX, glossaryAnchorId, type GlossaryParseContext, type GlossaryUseIssue, type GlossaryUseResult } from './uses.js';
export { entriesOfMarkdown, termsBlocksOf, entryKind, entryList, headwordOf, mergeEntries, type TermsBlock, type TermsIssue } from './entries.js';
export { glossaryCarryAfter, bookGlossarySeed } from './carry.js';
export { glossaryWarnings, glossaryWarningText, type GlossaryWarning, type GlossaryWarningProblem, type GlossaryUnmarkedWarning } from './warnings.js';
export { unmarkedUses, type UnmarkedUse } from './unmarked.js';
export { GLOSSARY_STYLE_ID, glossaryParagraphStyle } from './list.js';
