// The engine already owns the four ICU dictionaries. Keep the public
// readiness and attribution API without another packed copy or a JS trie.
import { loadLayoutEngine, readyLayoutEngine } from '../../knuthPlass/wasm/engine.js';
import { languageSession } from '../../session/language.js';
import { NOTICE as thai } from './data/thai.js';
import { NOTICE as lao } from './data/lao.js';
import { NOTICE as khmer } from './data/khmer.js';
import { NOTICE as myanmar } from './data/myanmar.js';
import { WORD_LIST_SCRIPTS, contentScripts, hasWordListScript, wordListScriptsIn, wordPieces, type WordListScript } from './scripts.js';
import { runBoundaries, segmenterBoundaries } from './segmenter.js';

export { WORD_LIST_SCRIPTS, hasWordListScript, wordListScriptOf, wordListScriptsIn, type WordListScript } from './scripts.js';

const notices = { thai, lao, khmer, myanmar };
const loaded = new Set<WordListScript>();

export function wordListReady(script: WordListScript): boolean {
  return loaded.has(script);
}

export function wordListGeneration(): number {
  return loaded.size;
}

export function wordListNotices(): Partial<Record<WordListScript, string>> {
  const out: Partial<Record<WordListScript, string>> = {};
  for (const script of loaded) out[script] = notices[script];
  return out;
}

export async function loadWordLists(scripts: Iterable<WordListScript> = WORD_LIST_SCRIPTS): Promise<void> {
  const pending = new Set(scripts);
  if (!pending.size) return;
  const { instance } = await loadLayoutEngine();
  const missing = [...pending].filter(s => !loaded.has(s));
  if (missing.length === 0) return;
  languageSession(instance).wordListBreaks('', missing);
  for (const script of missing) loaded.add(script);
}

export function contentNeedsWordLists(content: { markdown: string; resources?: unknown }): boolean {
  for (const script of contentScripts(content)) if (!loaded.has(script)) return true;
  return false;
}

export function loadContentWordLists(content: { markdown: string; resources?: unknown }): Promise<void> {
  return loadWordLists(contentScripts(content));
}

/** UTF-16 offsets, excluding either edge of a word. The browser's
 *  Intl.Segmenter gives provisional breaks during asynchronous startup. */
export function wordListBreaks(text: string): number[] {
  if (!hasWordListScript(text)) return [];
  const instance = readyLayoutEngine();
  if (!instance) {
    void loadWordLists(wordListScriptsIn(text)).catch(() => undefined);
    return runBoundaries(text, segmenterBoundaries);
  }
  const breaks = languageSession(instance).wordListBreaks(text);
  if (loaded.size < WORD_LIST_SCRIPTS.length) for (const script of wordListScriptsIn(text)) loaded.add(script);
  return breaks;
}

export function withWordListPieces(parts: readonly string[]): string[] {
  return wordPieces(parts, wordListBreaks);
}
