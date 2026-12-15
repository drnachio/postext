// Line breaks inside text written without spaces between its words (#2015):
// Thai, Lao, Khmer and Myanmar, found with ICU's word lists.
export { WORD_LIST_SCRIPTS, wordListScriptOf, hasWordListScript, wordListScriptsIn, type WordListScript } from './scripts.js';
export { loadWordLists, loadContentWordLists, contentNeedsWordLists, wordListReady, wordListGeneration, wordListNotices, unpackWordList, type WordList } from './lists.js';
export { wordListBreaks, listBoundaries, withWordListPieces } from './segment.js';
export { useWasmWordSeg } from './wasm.js';
