// postext/braille (#1977): a book's text and formulas in braille, as a BRF
// file (North American Braille ASCII) or a PEF document.

export { renderToBrf, renderToPef, brfOf } from './document.js';
export { brailleToPef, type PefOptions } from './pef.js';
export { translateText, translatePieces, brailleNumber, normalizeForBraille, type BraillePiece, type TranslateOptions, type TranslateReport } from './translate.js';
export { brailleAscii, asciiBraille, cell as brailleCell, cells as brailleCells } from './cells.js';
export { CODE_TABLES as BRAILLE_TABLES, UEB_WORDSIGNS, type CodeTable as BrailleTable } from './codes.js';
export { wrapCells } from './pager.js';
export type { BrailleChapter, BrailleDocumentOptions, BraillePefResult, BrailleResult, BrailleWarning } from './types.js';
export { DEFAULT_BRAILLE_CONFIG, BRAILLE_CODES, BRAILLE_GRADES, BRAILLE_MATH_CODES, resolveBrailleConfig } from '../defaults/output/braille.js';
export type { BrailleConfig, BrailleCode, BrailleGrade, BrailleMathCode, ResolvedBrailleConfig } from '../types.js';
