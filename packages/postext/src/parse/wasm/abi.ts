/**
 * Shared ABI constants, WASM views, option flags, and runtime counters for
 * the Rust Enriched-Markdown parser (`rust/crates/parse`, #2407).
 */

import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';
import type { ContainerName, DirectiveName, ListKind, ParseOptions } from '../types.js';

export interface ParseWasmExports {
  memory: WebAssembly.Memory;
  prs_stage_utf8(byteLen: number): number;
  prs_parse_chapter(byteLen: number, optionsFlags: number): number;
  prs_out_meta_ptr(): number;
}

export const BLOCK_STRIDE = 12;
export const SPAN_STRIDE = 6;
export const ATTR_STRIDE = 8;
export const ISSUE_STRIDE = 6;

export const OPT_FENCES = 1 << 0;
export const OPT_INDENTED_CODE = 1 << 1;
export const OPT_SCORES = 1 << 2;
export const OPT_DIAGRAMS = 1 << 3;
export const OPT_PLUS_UNDERLINE = 1 << 4;
export const OPT_GFM = 1 << 5;
export const OPT_EDITING = 1 << 6;
export const OPT_HAS_CODE_CALLOUTS = 1 << 7;
export const OPT_HAS_DIAGRAM_INPUTS = 1 << 8;

export const BLK_PARAGRAPH = 0;
export const BLK_HEADING = 1;
export const BLK_BLOCKQUOTE = 2;
export const BLK_LIST_ITEM = 3;
export const BLK_MATH_DISPLAY = 4;
export const BLK_RESOURCE = 5;
export const BLK_DIRECTIVE = 6;
export const BLK_CONTAINER_START = 7;
export const BLK_CONTAINER_END = 8;
export const BLK_VERSE_BAYT = 10;

export const BFLAG_PLAIN_IDENTITY = 1 << 0;
export const BFLAG_TS_INLINE = 1 << 1;
export const BFLAG_CONTINUES_PARA = 1 << 2;
export const BFLAG_GFM_BREAK = 1 << 3;
export const BFLAG_TASK_CHECKED = 1 << 4;
export const BFLAG_HAS_START_NUMBER = 1 << 5;
export const BFLAG_HAS_FN_DEF = 1 << 6;
export const BFLAG_TEXT_IN_POOL = 1 << 7;
export const BFLAG_LINE_FEED_AFTER = 1 << 8;
export const BFLAG_HAS_ATTR_SOURCES = 1 << 9;
export const BFLAG_MULTILINE = 1 << 10;
export const BFLAG_HAS_SLOT = 1 << 11;
export const BFLAG_LIST_KIND_SHIFT = 12;
export const BFLAG_LIST_DEPTH_SHIFT = 14;

export const SFLAG_BOLD = 1 << 0;
export const SFLAG_ITALIC = 1 << 1;
export const SFLAG_TEXT_IN_POOL = 1 << 2;
export const SFLAG_RUBY = 1 << 3;
export const SFLAG_RUBY_GROUP = 1 << 4;
export const SFLAG_RUBY_RT_IN_POOL = 1 << 5;
export const SFLAG_SEP_TAB = 1 << 6;
export const SFLAG_SEP_NL = 1 << 7;

export const AFLAG_QUOTED = 1 << 0;
export const AFLAG_FLAG = 1 << 1;
export const AFLAG_IS_ID_SHORTHAND = 1 << 4;
export const AFLAG_IS_SLOT = 1 << 6;

export const ISSUE_UNCLOSED_MATH_BLOCK = 0;
export const ISSUE_UNCLOSED_CONTAINER = 1;
export const ISSUE_STRAY_FENCE = 2;

export const CF_HAS_TOC = 1 << 0;
export const CF_HAS_INDEX = 1 << 1;
export const CF_HAS_SOLUTIONS = 1 << 2;
export const CF_HAS_GLOSSARY = 1 << 3;
export const CF_HAS_RESOURCE = 1 << 4;
export const CF_HAS_VERSE = 1 << 5;
export const CF_HAS_MATH_DISPLAY = 1 << 6;
export const CF_HAS_BACKTICK = 1 << 7;
export const CF_HAS_CONTAINER_ID = 1 << 8;
export const CF_HAS_DIR_OR_LANG = 1 << 9;
export const CF_HAS_QUOTES = 1 << 10;
export const CF_HAS_FOOTNOTE_DEF = 1 << 11;
export const CF_HAS_HEADING = 1 << 13;

export const DIRECTIVE_NAMES: readonly DirectiveName[] = [
  'pagebreak', 'numbering', 'columnbreak', 'space', 'toc', 'index', 'bibliography',
  'references', 'verse', 'page', 'strip', 'figure', 'solutions', 'terms', 'glossary',
];

export const CONTAINER_NAMES: readonly ContainerName[] = [
  'callout', 'paragraphs', 'part', 'columns', 'paper', 'diecut', 'frame',
  'abstract', 'acknowledgments', 'acknowledgements', 'data-availability', 'conflict', 'supplementary',
];

export const LIST_KINDS: readonly ListKind[] = ['unordered', 'ordered', 'task'];

export const encoder = new TextEncoder();
const decoder = new TextDecoder();

let cachedInstance: WebAssembly.Instance | null = null;
let cachedExports: ParseWasmExports | null = null;
let memBuf: ArrayBuffer | null = null;
export let u8View!: Uint8Array;
export let u32View!: Uint32Array;

let wasmEnabled = true;

/** Runtime counters for benchmark/diagnostic hit-rate reporting. */
export interface ParseWasmStats {
  chaptersWasm: number;
  chaptersFallback: number;
  blocksRustTotal: number;
  blocksRustInline: number;
  blocksTsInline: number;
}

export const stats: ParseWasmStats = {
  chaptersWasm: 0,
  chaptersFallback: 0,
  blocksRustTotal: 0,
  blocksRustInline: 0,
  blocksTsInline: 0,
};

export function getParseWasmStats(): Readonly<ParseWasmStats> {
  return { ...stats };
}

export function resetParseWasmStats(): void {
  stats.chaptersWasm = 0;
  stats.chaptersFallback = 0;
  stats.blocksRustTotal = 0;
  stats.blocksRustInline = 0;
  stats.blocksTsInline = 0;
}

export function useWasmMarkdownParser(on: boolean): void {
  wasmEnabled = on;
}

export function getExports(): ParseWasmExports | null {
  if (!wasmEnabled) return null;
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst === cachedInstance) return cachedExports;
  cachedInstance = inst;
  memBuf = null;
  const x = inst.exports as unknown as Partial<ParseWasmExports>;
  cachedExports = typeof x.prs_parse_chapter === 'function' ? (x as ParseWasmExports) : null;
  return cachedExports;
}

export function bindBufferView(buf: ArrayBuffer): void {
  if (buf !== memBuf) {
    memBuf = buf;
    u8View = new Uint8Array(buf);
    u32View = new Uint32Array(buf);
  }
}

export function refreshViews(mem: WebAssembly.Memory): void {
  bindBufferView(mem.buffer);
}

export function encodeOptions(options?: ParseOptions): number {
  let flags = 0;
  if (options?.fences !== false) flags |= OPT_FENCES;
  if (options?.indentedCode === true) flags |= OPT_INDENTED_CODE;
  if (options?.scores !== false) flags |= OPT_SCORES;
  if (options?.diagrams !== false) flags |= OPT_DIAGRAMS;
  if (options?.plusUnderline === true) flags |= OPT_PLUS_UNDERLINE;
  if (options?.gfm === true) flags |= OPT_GFM;
  if (options?.editing === true) flags |= OPT_EDITING;
  if (options?.codeCallouts) flags |= OPT_HAS_CODE_CALLOUTS;
  if (options?.diagramInputs) flags |= OPT_HAS_DIAGRAM_INPUTS;
  return flags;
}

export function decodePoolStr(stringsPtr: number, off: number, len: number): string {
  if (len === 0) return '';
  return decoder.decode(u8View.subarray(stringsPtr + off, stringsPtr + off + len));
}

export function makeIdentityMap(start: number, len: number): number[] {
  const map = new Array<number>(len);
  for (let i = 0; i < len; i++) map[i] = start + i;
  return map;
}
