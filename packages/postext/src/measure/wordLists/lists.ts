// The word lists of the scripts written without spaces (#2015), loaded one
// script at a time when a text first needs one ({@link loadWordLists}): each
// is a module of its own (`data/<script>.ts`, ICU's lists, packed), which a
// bundler splits off, so a book in Latin letters never fetches one.

import { inflateSync } from '../../util/compress.js';
import { WORD_LIST_SCRIPTS, wordListScriptsIn, type WordListScript } from './scripts.js';
import { compileWasmWordList, getWordSegExports, type WordSegWasmExports } from './wasm.js';

/** A list ready to look words up in. */
export interface WordList {
  words: ReadonlySet<string>;
  /** The longest word, in UTF-16 code units. */
  longest: number;
  /** The list's licence notice. */
  notice: string;
}

/** What a data module exports (see scripts/word-lists.mjs). */
interface PackedList {
  NOTICE: string;
  ALPHABET: string;
  PREFIX: number;
  WORDS: string;
  /** When true, `WORDS` is raw-DEFLATE + base64 of the front-coded string. */
  DEFLATED?: boolean;
  LONGEST: number;
}

/** The codes a packed list is written with: printable ASCII but the quote
 *  and the backslash (scripts/word-lists.mjs), indexed as a 128-entry LUT (#2160). */
const CODE_LUT = (() => {
  const lut = new Int8Array(128).fill(-1);
  let idx = 0;
  for (let c = 0x21; c <= 0x7e; c++) if (c !== 0x27 && c !== 0x5c) lut[c] = idx++;
  return lut;
})();

/** Inflate (when `DEFLATED`) or copy the ASCII front-coded byte stream of a packed list. */
function packedWordsBytes(packed: PackedList): Uint8Array {
  const raw = packed.WORDS;
  if (packed.DEFLATED) {
    const bin = atob(raw);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    return inflateSync(bytes);
  }
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  return bytes;
}

/** Materialise the JS `Set<string>` of a packed list (used when WASM is off or `.words` is read). */
function unpackWordSet(packed: PackedList): ReadonlySet<string> {
  const words = new Set<string>();
  let word = '';
  let started = false;
  const { ALPHABET, PREFIX } = packed;
  const bytes = packedWordsBytes(packed);
  for (let i = 0; i < bytes.length; i++) {
    const code = CODE_LUT[bytes[i]!]!;
    if (code < PREFIX) {
      if (started) words.add(word);
      word = word.slice(0, code);
      started = true;
    } else {
      word += ALPHABET[code - PREFIX]!;
    }
  }
  if (started) words.add(word);
  return words;
}

class CompiledWordList {
  private wasmPtr = 0;
  private cachedWords: ReadonlySet<string> | null = null;
  constructor(private readonly packed: PackedList) {}

  ensureWasm(x: WordSegWasmExports): number {
    if (this.wasmPtr === 0) {
      const bytes = packedWordsBytes(this.packed);
      this.wasmPtr = compileWasmWordList(x, this.packed.ALPHABET, this.packed.PREFIX, bytes, this.packed.LONGEST);
    }
    return this.wasmPtr;
  }

  ensureWords(): ReadonlySet<string> {
    return (this.cachedWords ??= unpackWordSet(this.packed));
  }
}

const compiledLists = new WeakMap<WordList, CompiledWordList>();

/** The compiled WASM dictionary pointer for `list`, or 0 for hand-crafted lists. */
export function wordListWasmDict(list: WordList, x: WordSegWasmExports): number {
  const entry = compiledLists.get(list);
  return entry ? entry.ensureWasm(x) : 0;
}

/** The words of a packed list. `.words` unpacks lazily on first access so
 *  WASM segmentation never allocates a multi-MB V8 `Set<string>` (#2201). */
export function unpackWordList(packed: PackedList): WordList {
  const entry = new CompiledWordList(packed);
  const list: WordList = {
    get words(): ReadonlySet<string> {
      return entry.ensureWords();
    },
    longest: packed.LONGEST,
    notice: packed.NOTICE,
  };
  compiledLists.set(list, entry);
  return list;
}

const lists = new Map<WordListScript, WordList>();
const loading = new Map<WordListScript, Promise<WordList>>();
/** Bumped each time a list arrives: joins the measure cache's keys of the
 *  text of a script with a list ({@link wordListKey}). */
let generation = 0;

function importList(script: WordListScript): Promise<PackedList> {
  switch (script) {
    case 'thai': return import('./data/thai.js');
    case 'lao': return import('./data/lao.js');
    case 'khmer': return import('./data/khmer.js');
    case 'myanmar': return import('./data/myanmar.js');
  }
}

/** The list of `script`, when it has been loaded. */
export function wordListOf(script: WordListScript): WordList | undefined {
  return lists.get(script);
}

/** Whether the list of `script` is loaded. */
export function wordListReady(script: WordListScript): boolean {
  return lists.has(script);
}

/**
 * Load the word lists of `scripts` (every script with a list when none is
 * named), each once. Until a script's list is loaded, its text is broken
 * where the runtime's own word segmenter breaks it (`Intl.Segmenter`, the
 * same lists in a browser with ICU), and a load is started on first use;
 * call this before laying out to have the lists' breaks from the start.
 */
export async function loadWordLists(scripts: Iterable<WordListScript> = WORD_LIST_SCRIPTS): Promise<void> {
  await Promise.all([...scripts].map((script) => {
    if (lists.has(script)) return undefined;
    let pending = loading.get(script);
    if (!pending) {
      pending = importList(script).then((packed) => {
        const list = unpackWordList(packed);
        const x = getWordSegExports();
        if (x) wordListWasmDict(list, x);
        lists.set(script, list);
        generation++;
        return list;
      });
      pending.catch(() => loading.delete(script));
      loading.set(script, pending);
    }
    return pending;
  }));
}

/** Start loading the list of `script` in the background, once. */
export function requestWordList(script: WordListScript): void {
  if (lists.has(script) || loading.has(script)) return;
  loadWordLists([script]).catch(() => undefined);
}

/** Which lists are loaded, for the measure cache's key: a text measured
 *  before a list arrived is measured again after. */
export function wordListGeneration(): number {
  return generation;
}

/** The licence notices of the lists loaded, by script. */
export function wordListNotices(): Partial<Record<WordListScript, string>> {
  const out: Partial<Record<WordListScript, string>> = {};
  for (const [script, list] of lists) out[script] = list.notice;
  return out;
}

/** The scripts with a word list a document's text holds: its Markdown and
 *  its resources (captions, table cells). */
function contentScripts(content: { markdown: string; resources?: unknown }): Set<WordListScript> {
  const found = wordListScriptsIn(content.markdown);
  if (content.resources !== undefined) for (const s of wordListScriptsIn(JSON.stringify(content.resources))) found.add(s);
  return found;
}

/** Whether a document holds text of a script whose word list is not
 *  loaded yet. */
export function contentNeedsWordLists(content: { markdown: string; resources?: unknown }): boolean {
  for (const script of contentScripts(content)) if (!lists.has(script)) return true;
  return false;
}

/** Load the word lists a document's text needs (#2015), before it is laid
 *  out: none for a document without Thai, Lao, Khmer or Myanmar. */
export function loadContentWordLists(content: { markdown: string; resources?: unknown }): Promise<void> {
  const scripts = contentScripts(content);
  return scripts.size === 0 ? Promise.resolve() : loadWordLists(scripts);
}
