/**
 * JavaScript bridge to the Rust Enriched-Markdown parser (`rust/crates/parse`,
 * exported from the unified `postext-wasm` module, #2407).
 *
 * Stages chapter UTF-8 directly into WASM linear memory via `TextEncoder.encodeInto`,
 * parses in a single Rust pass, and decodes flat `u32` buffers using zero-copy
 * `markdown.slice(u16Start, u16End)` for plain/ruby/verse/attr strings.
 */

import { readyWasmInstance } from '../knuthPlass/wasm/engine.js';
import type {
  BlockSlot,
  ContainerName,
  ContentBlock,
  DirectiveAttrs,
  DirectiveName,
  InlineRuby,
  InlineSpan,
  ListKind,
  ParseIssue,
  ParseOptions,
} from './types.js';
import type { SourceRange } from '../composed/types.js';
import { trimLine } from './edges.js';
import { createVerseParsing } from './blockParser/verse.js';
import type { ParseState } from './blockParser/parseState.js';
import {
  BREAK_PLACEHOLDER,
  TITLE_BREAK_RE,
  extractInlineChips,
  extractInlineRefs,
  extractInlineSwatches,
  injectChipSpans,
  injectRefSpans,
  injectSwatchSpans,
  parseInlineFormatting,
  protectCodeSpans,
  readEscapes,
  titleBreakIndices,
  trimSpans,
} from './inlineFormatting.js';
import { extractInlineMath, fixMathSourceMap, injectMathSpans } from './inlineMath.js';
import { buildBlockMapping } from './sourceMapping.js';
import { markerEscaped } from './blockParser/markerEscapes.js';
import { withChipSources } from './blockParser.js';
import { keptRunsCheck } from './blockParser/keptRuns.js';

interface ParseWasmExports {
  memory: WebAssembly.Memory;
  prs_stage_utf8(byteLen: number): number;
  prs_parse_chapter(byteLen: number, optionsFlags: number): number;
  prs_out_meta_ptr(): number;
}

const BLOCK_STRIDE = 12;
const SPAN_STRIDE = 6;
const ATTR_STRIDE = 8;
const ISSUE_STRIDE = 6;

const OPT_FENCES = 1 << 0;
const OPT_INDENTED_CODE = 1 << 1;
const OPT_SCORES = 1 << 2;
const OPT_DIAGRAMS = 1 << 3;
const OPT_PLUS_UNDERLINE = 1 << 4;
const OPT_GFM = 1 << 5;
const OPT_EDITING = 1 << 6;
const OPT_HAS_CODE_CALLOUTS = 1 << 7;
const OPT_HAS_DIAGRAM_INPUTS = 1 << 8;

const BLK_PARAGRAPH = 0;
const BLK_HEADING = 1;
const BLK_BLOCKQUOTE = 2;
const BLK_LIST_ITEM = 3;
const BLK_MATH_DISPLAY = 4;
const BLK_RESOURCE = 5;
const BLK_DIRECTIVE = 6;
const BLK_CONTAINER_START = 7;
const BLK_CONTAINER_END = 8;
const BLK_VERSE_BAYT = 10;

const BFLAG_PLAIN_IDENTITY = 1 << 0;
const BFLAG_TS_INLINE = 1 << 1;
const BFLAG_CONTINUES_PARA = 1 << 2;
const BFLAG_GFM_BREAK = 1 << 3;
const BFLAG_TASK_CHECKED = 1 << 4;
const BFLAG_HAS_START_NUMBER = 1 << 5;
const BFLAG_HAS_FN_DEF = 1 << 6;
const BFLAG_TEXT_IN_POOL = 1 << 7;
const BFLAG_LINE_FEED_AFTER = 1 << 8;
const BFLAG_HAS_ATTR_SOURCES = 1 << 9;
const BFLAG_MULTILINE = 1 << 10;
const BFLAG_HAS_SLOT = 1 << 11;
const BFLAG_LIST_KIND_SHIFT = 12;
const BFLAG_LIST_DEPTH_SHIFT = 14;

const SFLAG_BOLD = 1 << 0;
const SFLAG_ITALIC = 1 << 1;
const SFLAG_TEXT_IN_POOL = 1 << 2;
const SFLAG_RUBY = 1 << 3;
const SFLAG_RUBY_GROUP = 1 << 4;
const SFLAG_RUBY_RT_IN_POOL = 1 << 5;
const SFLAG_SEP_TAB = 1 << 6;
const SFLAG_SEP_NL = 1 << 7;

const AFLAG_QUOTED = 1 << 0;
const AFLAG_FLAG = 1 << 1;
const AFLAG_IS_ID_SHORTHAND = 1 << 4;
const AFLAG_IS_SLOT = 1 << 6;

const ISSUE_UNCLOSED_MATH_BLOCK = 0;
const ISSUE_UNCLOSED_CONTAINER = 1;
const ISSUE_STRAY_FENCE = 2;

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

const DIRECTIVE_NAMES: readonly DirectiveName[] = [
  'pagebreak', 'numbering', 'columnbreak', 'space', 'toc', 'index', 'bibliography',
  'references', 'verse', 'page', 'strip', 'figure', 'solutions', 'terms', 'glossary',
];

const CONTAINER_NAMES: readonly ContainerName[] = [
  'callout', 'paragraphs', 'part', 'columns', 'paper', 'diecut', 'frame',
  'abstract', 'acknowledgments', 'acknowledgements', 'data-availability', 'conflict', 'supplementary',
];

const LIST_KINDS: readonly ListKind[] = ['unordered', 'ordered', 'task'];

const encoder = new TextEncoder();
const decoder = new TextDecoder();

let cachedExports: ParseWasmExports | null = null;
let memBuf: ArrayBuffer | null = null;
let u8View!: Uint8Array;
let u32View!: Uint32Array;

let wasmEnabled = true;

/** Runtime counters for benchmark/diagnostic hit-rate reporting. */
export interface ParseWasmStats {
  chaptersWasm: number;
  chaptersFallback: number;
  blocksRustTotal: number;
  blocksRustInline: number;
  blocksTsInline: number;
}

const stats: ParseWasmStats = {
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

function getExports(): ParseWasmExports | null {
  if (!wasmEnabled) return null;
  if (cachedExports) return cachedExports;
  const inst = readyWasmInstance();
  if (!inst) return null;
  const x = inst.exports as unknown as Partial<ParseWasmExports>;
  if (typeof x.prs_parse_chapter !== 'function') return null;
  cachedExports = x as ParseWasmExports;
  return cachedExports;
}

function refreshViews(mem: WebAssembly.Memory): void {
  const buf = mem.buffer;
  if (buf !== memBuf) {
    memBuf = buf;
    u8View = new Uint8Array(buf);
    u32View = new Uint32Array(buf);
  }
}

function encodeOptions(options?: ParseOptions): number {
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

function decodePoolStr(stringsPtr: number, off: number, len: number): string {
  if (len === 0) return '';
  return decoder.decode(u8View.subarray(stringsPtr + off, stringsPtr + off + len));
}

function makeIdentityMap(start: number, len: number): number[] {
  const map = new Array<number>(len);
  for (let i = 0; i < len; i++) map[i] = start + i;
  return map;
}

function decodeDirectiveAttrs(
  markdown: string,
  attrsBase: number,
  attrStart: number,
  attrCount: number,
): DirectiveAttrs {
  const out: DirectiveAttrs = {};
  for (let k = 0; k < attrCount; k++) {
    const o = attrsBase + (attrStart + k) * ATTR_STRIDE;
    const flags = u32View[o + 6]!;
    const key = (flags & AFLAG_IS_ID_SHORTHAND) !== 0 ? 'id' : markdown.slice(u32View[o]!, u32View[o + 1]!);
    const val = (flags & AFLAG_FLAG) !== 0 ? '' : markdown.slice(u32View[o + 2]!, u32View[o + 3]!);
    out[key] = val;
  }
  return out;
}

function decodeContainerAttrs(
  markdown: string,
  attrsBase: number,
  attrStart: number,
  attrCount: number,
  wantSources: boolean,
  wantSlot: boolean,
): { attrs: DirectiveAttrs; attrSources?: Record<string, SourceRange>; slot?: BlockSlot } {
  const attrs: DirectiveAttrs = {};
  let attrSources: Record<string, SourceRange> | undefined;
  let slot: BlockSlot | undefined;
  if (wantSources && attrCount > 0) attrSources = {};
  for (let k = 0; k < attrCount; k++) {
    const o = attrsBase + (attrStart + k) * ATTR_STRIDE;
    const flags = u32View[o + 6]!;
    const key = (flags & AFLAG_IS_ID_SHORTHAND) !== 0 ? 'id' : markdown.slice(u32View[o]!, u32View[o + 1]!);
    const val = (flags & AFLAG_FLAG) !== 0 ? '' : markdown.slice(u32View[o + 2]!, u32View[o + 3]!);
    attrs[key] = val;
    if (attrSources) {
      attrSources[key] = { sourceStart: u32View[o + 4]!, sourceEnd: u32View[o + 5]! };
    }
    if (wantSlot && (flags & AFLAG_IS_SLOT) !== 0) {
      slot = { name: val.trim(), sourceStart: u32View[o + 4]!, sourceEnd: u32View[o + 5]! };
    }
  }
  return { attrs, attrSources, slot };
}

function decodeHeadingAttrs(
  markdown: string,
  attrsBase: number,
  attrStart: number,
  attrCount: number,
  wantSources: boolean,
  wantSlot: boolean,
): { attrs?: DirectiveAttrs; attrSources?: Record<string, { start: number; end: number }>; slot?: BlockSlot } {
  if (attrCount === 0) return {};
  const attrs: DirectiveAttrs = {};
  let attrSources: Record<string, { start: number; end: number }> | undefined;
  let slot: BlockSlot | undefined;
  for (let k = 0; k < attrCount; k++) {
    const o = attrsBase + (attrStart + k) * ATTR_STRIDE;
    const flags = u32View[o + 6]!;
    const key = (flags & AFLAG_IS_ID_SHORTHAND) !== 0 ? 'id' : markdown.slice(u32View[o]!, u32View[o + 1]!);
    const val = (flags & AFLAG_FLAG) !== 0 ? '' : markdown.slice(u32View[o + 2]!, u32View[o + 3]!);
    attrs[key] = val;
    if (wantSources && (flags & AFLAG_QUOTED) !== 0) {
      attrSources ??= {};
      attrSources[key] = { start: u32View[o + 4]!, end: u32View[o + 5]! };
    }
    if (wantSlot && (flags & AFLAG_IS_SLOT) !== 0) {
      slot = { name: val.trim(), sourceStart: u32View[o + 4]!, sourceEnd: u32View[o + 5]! };
    }
  }
  return { attrs, attrSources, slot };
}

function decodeRustSpans(
  markdown: string,
  spansBase: number,
  smapBase: number,
  stringsPtr: number,
  spanStart: number,
  spanCount: number,
  smapStart: number,
): { text: string; spans: InlineSpan[]; sourceMap: number[] } {
  const spans = new Array<InlineSpan>(spanCount);
  let text = '';
  for (let k = 0; k < spanCount; k++) {
    const o = spansBase + (spanStart + k) * SPAN_STRIDE;
    const sflags = u32View[o]!;
    let sText: string;
    if ((sflags & SFLAG_SEP_TAB) !== 0) sText = '\t';
    else if ((sflags & SFLAG_SEP_NL) !== 0) sText = '\n';
    else if ((sflags & SFLAG_TEXT_IN_POOL) !== 0) sText = decodePoolStr(stringsPtr, u32View[o + 1]!, u32View[o + 2]!);
    else sText = markdown.slice(u32View[o + 1]!, u32View[o + 2]!);

    text += sText;
    const span: InlineSpan = {
      text: sText,
      bold: (sflags & SFLAG_BOLD) !== 0,
      italic: (sflags & SFLAG_ITALIC) !== 0,
    };
    if ((sflags & SFLAG_RUBY) !== 0) {
      const rtText = (sflags & SFLAG_RUBY_RT_IN_POOL) !== 0
        ? decodePoolStr(stringsPtr, u32View[o + 3]!, u32View[o + 4]!)
        : markdown.slice(u32View[o + 3]!, u32View[o + 4]!);
      const ruby: InlineRuby = (sflags & SFLAG_RUBY_GROUP) !== 0
        ? { text: rtText, group: true, id: u32View[o + 5]! }
        : { text: rtText, id: u32View[o + 5]! };
      span.ruby = ruby;
    }
    spans[k] = span;
  }
  const len = text.length;
  const sourceMap = new Array<number>(len);
  const smBase = smapBase + smapStart;
  for (let k = 0; k < len; k++) sourceMap[k] = u32View[smBase + k]!;
  return { text, spans, sourceMap };
}

function parseHeadingInlineTs(
  markdown: string,
  contentStart: number,
  contentEnd: number,
  srcEnd: number,
  issues: ParseIssue[],
  inline: { plusUnderline: true } | undefined,
): { text: string; spans: InlineSpan[]; sourceMap: number[]; titleBreaks: number[] } {
  let headingRawContent = markdown.slice(contentStart, contentEnd);
  headingRawContent = headingRawContent.replace(TITLE_BREAK_RE, BREAK_PLACEHOLDER);
  headingRawContent = markerEscaped(headingRawContent);
  const chipExtract = extractInlineChips(readEscapes(protectCodeSpans(headingRawContent)), contentStart);
  const refExtract = extractInlineRefs(chipExtract.cleaned, contentStart);
  const swExtract = extractInlineSwatches(refExtract.cleaned, contentStart);
  const { cleaned, maths, issues: mathIssues } = extractInlineMath(swExtract.cleaned, null, contentStart, srcEnd);
  issues.push(...mathIssues);
  const rawSpans = injectChipSpans(
    injectRefSpans(
      injectSwatchSpans(
        injectMathSpans(trimSpans(parseInlineFormatting(cleaned, inline)), maths),
        swExtract.swatches,
      ),
      refExtract.refs,
    ),
    chipExtract.chips,
    inline,
  );
  const mapping = withChipSources(markdown, buildBlockMapping(markdown, contentStart, srcEnd, rawSpans, false));
  fixMathSourceMap(markdown, mapping.text, mapping.spans, mapping.sourceMap);
  const titleBreaks = titleBreakIndices(mapping.text);
  return {
    text: mapping.text,
    spans: mapping.spans.length > 0 ? mapping.spans : [{ text: '', bold: false, italic: false }],
    sourceMap: mapping.sourceMap,
    titleBreaks,
  };
}

export interface WasmParseResult {
  blocks: ContentBlock[];
  issues: ParseIssue[];
  contentsFlags: number;
}

const EMPTY_LINES: string[] = [];
const EMPTY_OFFSETS: number[] = [];
const NO_LINE_END = (): number => 0;
const NOT_EXERCISE = (): boolean => false;
const EMPTY_LINK_DEFS = new Map();

/**
 * Attempts to parse `markdown` using the Rust WASM Enriched-Markdown parser.
 * Returns `null` when WASM is unavailable or when the chapter uses a construct
 * delegated to the TypeScript parser (`editing`, `indentedCode`, composed pages,
 * comics, figures, exercises, code fences, GFM tables/images/link-defs, stanza verse).
 */
export function parseBlocksWasm(markdown: string, options?: ParseOptions): WasmParseResult | null {
  const x = getExports();
  if (!x) return null;

  const optFlags = encodeOptions(options);
  // Early bailout before touching WASM linear memory for editing/indentedCode.
  if ((optFlags & (OPT_EDITING | OPT_INDENTED_CODE)) !== 0) {
    stats.chaptersFallback++;
    return null;
  }

  const maxBytes = markdown.length * 3;
  const stagePtr = x.prs_stage_utf8(maxBytes);
  refreshViews(x.memory);
  const { written } = encoder.encodeInto(markdown, u8View.subarray(stagePtr, stagePtr + maxBytes));

  const status = x.prs_parse_chapter(written, optFlags);
  if (status === 0) {
    stats.chaptersFallback++;
    return null;
  }

  const metaPtr = x.prs_out_meta_ptr();
  refreshViews(x.memory);
  const mb = metaPtr >>> 2;
  const blocksPtr = u32View[mb]!;
  const blockCount = u32View[mb + 1]!;
  const spansPtr = u32View[mb + 2]!;
  const attrsPtr = u32View[mb + 4]!;
  const smapPtr = u32View[mb + 6]!;
  const issuesPtr = u32View[mb + 8]!;
  const issueCount = u32View[mb + 9]!;
  const stringsPtr = u32View[mb + 10]!;
  const contentsFlags = u32View[mb + 12]!;
  const rustInline = u32View[mb + 13]!;
  const tsInline = u32View[mb + 14]!;

  stats.chaptersWasm++;
  stats.blocksRustTotal += blockCount;
  stats.blocksRustInline += rustInline;
  stats.blocksTsInline += tsInline;

  const blocksBase = blocksPtr >>> 2;
  const spansBase = spansPtr >>> 2;
  const attrsBase = attrsPtr >>> 2;
  const smapBase = smapPtr >>> 2;
  const issuesBase = issuesPtr >>> 2;

  const blocks = new Array<ContentBlock>(blockCount);
  const issues: ParseIssue[] = [];

  // Lazily construct TS inline helper ONLY if at least one block needs TS inline.
  const inlineOpts = options?.plusUnderline ? { plusUnderline: true as const } : undefined;
  let breakingRun: ReturnType<typeof createVerseParsing>['breakingRun'] | undefined;
  const getBreakingRun = (): ReturnType<typeof createVerseParsing>['breakingRun'] => {
    if (!breakingRun) {
      const state = {} as ParseState;
      breakingRun = createVerseParsing({
        markdown,
        issues,
        rawLines: EMPTY_LINES,
        lineOffsets: EMPTY_OFFSETS,
        lineEndOffset: NO_LINE_END,
        inExerciseText: NOT_EXERCISE,
        parse: state,
        inline: inlineOpts,
        editing: false,
        ...(options?.gfm === true ? { linkDefs: EMPTY_LINK_DEFS } : {}),
      }).breakingRun;
    }
    return breakingRun;
  };

  for (let i = 0; i < blockCount; i++) {
    const o = blocksBase + i * BLOCK_STRIDE;
    const kind = u32View[o]!;
    const flags = u32View[o + 1]!;
    const srcStart = u32View[o + 2]!;
    const srcEnd = u32View[o + 3]!;
    const textA = u32View[o + 4]!;
    const textB = u32View[o + 5]!;
    const spanStart = u32View[o + 6]!;
    const spanCount = u32View[o + 7]!;
    const attrStart = u32View[o + 8]!;
    const attrCount = u32View[o + 9]!;
    const smapStart = u32View[o + 10]!;
    const meta = u32View[o + 11]!;

    if (kind === BLK_PARAGRAPH) {
      let fnDef: string | undefined;
      if ((flags & BFLAG_HAS_FN_DEF) !== 0 && attrCount > 0) {
        const ao = attrsBase + attrStart * ATTR_STRIDE;
        fnDef = markdown.slice(u32View[ao + 2]!, u32View[ao + 3]!);
      }
      const cont = (flags & BFLAG_CONTINUES_PARA) !== 0;
      if ((flags & BFLAG_PLAIN_IDENTITY) !== 0) {
        const text = markdown.slice(textA, textB);
        blocks[i] = {
          type: 'paragraph',
          text,
          spans: [{ text, bold: false, italic: false }],
          ...(cont ? { continuesParagraph: true } : {}),
          ...(fnDef !== undefined ? { footnoteDef: fnDef } : {}),
          sourceStart: srcStart,
          sourceEnd: srcEnd,
          sourceMap: makeIdentityMap(textA, textB - textA),
        };
      } else if ((flags & BFLAG_TS_INLINE) !== 0) {
        let paraLines: string[];
        if ((flags & BFLAG_MULTILINE) !== 0) {
          const raw = markdown.slice(srcStart, srcEnd).split('\n');
          paraLines = new Array<string>(raw.length);
          for (let k = 0; k < raw.length; k++) {
            const r = raw[k]!;
            paraLines[k] = trimLine(r.endsWith('\r') ? r.slice(0, -1) : r);
          }
        } else {
          paraLines = [markdown.slice(textA, textB)];
        }
        const mapping = getBreakingRun()(paraLines, srcStart, srcEnd, (flags & BFLAG_LINE_FEED_AFTER) !== 0);
        blocks[i] = {
          type: 'paragraph',
          text: mapping.text,
          spans: mapping.spans,
          ...(mapping.literalBreaks ? { literalBreaks: mapping.literalBreaks } : {}),
          ...(cont ? { continuesParagraph: true } : {}),
          ...(fnDef !== undefined ? { footnoteDef: fnDef } : {}),
          sourceStart: srcStart,
          sourceEnd: srcEnd,
          sourceMap: mapping.sourceMap,
        };
      } else {
        const decoded = decodeRustSpans(markdown, spansBase, smapBase, stringsPtr, spanStart, spanCount, smapStart);
        blocks[i] = {
          type: 'paragraph',
          text: decoded.text,
          spans: decoded.spans,
          ...(cont ? { continuesParagraph: true } : {}),
          ...(fnDef !== undefined ? { footnoteDef: fnDef } : {}),
          sourceStart: srcStart,
          sourceEnd: srcEnd,
          sourceMap: decoded.sourceMap,
        };
      }
      continue;
    }

    if (kind === BLK_HEADING) {
      const { attrs, attrSources, slot } = decodeHeadingAttrs(
        markdown,
        attrsBase,
        attrStart,
        attrCount,
        (flags & BFLAG_HAS_ATTR_SOURCES) !== 0,
        (flags & BFLAG_HAS_SLOT) !== 0,
      );
      if ((flags & BFLAG_PLAIN_IDENTITY) !== 0) {
        const text = markdown.slice(textA, textB);
        blocks[i] = {
          type: 'heading',
          text,
          spans: [{ text, bold: false, italic: false }],
          level: meta,
          ...(attrs ? { attrs } : {}),
          ...(attrSources ? { attrSources } : {}),
          ...(slot ? { slot } : {}),
          sourceStart: srcStart,
          sourceEnd: srcEnd,
          sourceMap: makeIdentityMap(textA, textB - textA),
        };
      } else if ((flags & BFLAG_TS_INLINE) !== 0) {
        const h = parseHeadingInlineTs(markdown, textA, textB, srcEnd, issues, inlineOpts);
        blocks[i] = {
          type: 'heading',
          text: h.text,
          spans: h.spans,
          level: meta,
          ...(attrs ? { attrs } : {}),
          ...(attrSources ? { attrSources } : {}),
          ...(h.titleBreaks.length > 0 ? { titleBreaks: h.titleBreaks } : {}),
          ...(slot ? { slot } : {}),
          sourceStart: srcStart,
          sourceEnd: srcEnd,
          sourceMap: h.sourceMap,
        };
      } else {
        const decoded = decodeRustSpans(markdown, spansBase, smapBase, stringsPtr, spanStart, spanCount, smapStart);
        blocks[i] = {
          type: 'heading',
          text: decoded.text,
          spans: decoded.spans.length > 0 ? decoded.spans : [{ text: '', bold: false, italic: false }],
          level: meta,
          ...(attrs ? { attrs } : {}),
          ...(attrSources ? { attrSources } : {}),
          ...(slot ? { slot } : {}),
          sourceStart: srcStart,
          sourceEnd: srcEnd,
          sourceMap: decoded.sourceMap,
        };
      }
      continue;
    }

    if (kind === BLK_VERSE_BAYT) {
      const attrs = decodeDirectiveAttrs(markdown, attrsBase, attrStart, attrCount);
      const decoded = decodeRustSpans(markdown, spansBase, smapBase, stringsPtr, spanStart, spanCount, smapStart);
      blocks[i] = {
        type: 'paragraph',
        text: decoded.text,
        spans: decoded.spans,
        verse: { attrs },
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap: decoded.sourceMap,
      };
      continue;
    }

    if (kind === BLK_CONTAINER_START) {
      const contName = CONTAINER_NAMES[meta >>> 24]!;
      const contId = meta & 0x00ff_ffff;
      const { attrs, attrSources, slot } = decodeContainerAttrs(
        markdown,
        attrsBase,
        attrStart,
        attrCount,
        (flags & BFLAG_HAS_ATTR_SOURCES) !== 0,
        (flags & BFLAG_HAS_SLOT) !== 0,
      );
      blocks[i] = {
        type: 'containerStart',
        text: '',
        spans: [],
        containerName: contName,
        containerAttrs: attrs,
        ...(attrSources ? { containerAttrSources: attrSources } : {}),
        containerId: contId,
        ...(slot ? { slot } : {}),
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap: [],
      };
      continue;
    }

    if (kind === BLK_CONTAINER_END) {
      const contName = CONTAINER_NAMES[meta >>> 24]!;
      const contId = meta & 0x00ff_ffff;
      blocks[i] = {
        type: 'containerEnd',
        text: '',
        spans: [],
        containerName: contName,
        containerId: contId,
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap: [],
      };
      continue;
    }

    if (kind === BLK_DIRECTIVE) {
      const dirName = DIRECTIVE_NAMES[meta]!;
      const dirAttrs = decodeDirectiveAttrs(markdown, attrsBase, attrStart, attrCount);
      blocks[i] = {
        type: 'directive',
        text: '',
        spans: [],
        directiveName: dirName,
        directiveAttrs: dirAttrs,
        ...((flags & BFLAG_GFM_BREAK) !== 0 ? { gfm: { construct: 'break' as const } } : {}),
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap: [],
      };
      continue;
    }

    if (kind === BLK_RESOURCE) {
      blocks[i] = {
        type: 'resourceBlock',
        text: '',
        spans: [],
        resourceId: markdown.slice(textA, textB),
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap: [],
      };
      continue;
    }

    if (kind === BLK_MATH_DISPLAY) {
      const tex = (flags & BFLAG_TEXT_IN_POOL) !== 0
        ? decodePoolStr(stringsPtr, textA, textB)
        : markdown.slice(textA, textB);
      blocks[i] = {
        type: 'mathDisplay',
        text: '',
        spans: [],
        tex,
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap: [],
      };
      continue;
    }

    if (kind === BLK_LIST_ITEM) {
      const listKind = LIST_KINDS[(flags >>> BFLAG_LIST_KIND_SHIFT) & 0x3]!;
      const depth = (flags >>> BFLAG_LIST_DEPTH_SHIFT) & 0x7;
      let text: string;
      let spans: InlineSpan[];
      let sourceMap: number[];
      let literalBreaks: ContentBlock['literalBreaks'];

      if ((flags & BFLAG_PLAIN_IDENTITY) !== 0) {
        text = markdown.slice(textA, textB);
        spans = [{ text, bold: false, italic: false }];
        sourceMap = makeIdentityMap(textA, textB - textA);
      } else if ((flags & BFLAG_TS_INLINE) !== 0) {
        const mapping = getBreakingRun()([markdown.slice(textA, textB)], textA, srcEnd, (flags & BFLAG_LINE_FEED_AFTER) !== 0);
        text = mapping.text;
        spans = mapping.spans.length > 0 ? mapping.spans : [{ text: '', bold: false, italic: false }];
        sourceMap = mapping.sourceMap;
        literalBreaks = mapping.literalBreaks;
      } else {
        const decoded = decodeRustSpans(markdown, spansBase, smapBase, stringsPtr, spanStart, spanCount, smapStart);
        text = decoded.text;
        spans = decoded.spans.length > 0 ? decoded.spans : [{ text: '', bold: false, italic: false }];
        sourceMap = decoded.sourceMap;
      }

      const block: ContentBlock = {
        type: 'listItem',
        text,
        spans,
        ...(literalBreaks ? { literalBreaks } : {}),
        depth,
        listKind,
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap,
      };
      if ((flags & BFLAG_HAS_START_NUMBER) !== 0) block.startNumber = meta;
      if (listKind === 'task') block.checked = (flags & BFLAG_TASK_CHECKED) !== 0;
      blocks[i] = block;
      continue;
    }

    if (kind === BLK_BLOCKQUOTE) {
      const raw = markdown.slice(srcStart, srcEnd).split('\n');
      const quoteLines = new Array<string>(raw.length);
      for (let k = 0; k < raw.length; k++) {
        const r = raw[k]!;
        quoteLines[k] = trimLine(r.endsWith('\r') ? r.slice(0, -1) : r).replace(/^>[ \t\u3000]?/, '');
      }
      const mapping = getBreakingRun()(quoteLines, srcStart, srcEnd, (flags & BFLAG_LINE_FEED_AFTER) !== 0, true);
      blocks[i] = {
        type: 'blockquote',
        text: mapping.text,
        spans: mapping.spans,
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap: mapping.sourceMap,
        ...(mapping.literalBreaks ? { literalBreaks: mapping.literalBreaks } : {}),
      };
    }
  }

  // Decode structural issues emitted by Rust (ordered with any TS inline issues by sourceStart).
  if (issueCount > 0) {
    const rustIssues = new Array<ParseIssue>(issueCount);
    for (let k = 0; k < issueCount; k++) {
      const o = issuesBase + k * ISSUE_STRIDE;
      const ikind = u32View[o]!;
      const isStart = u32View[o + 1]!;
      const isEnd = u32View[o + 2]!;
      const auxA = u32View[o + 3]!;
      const auxB = u32View[o + 4]!;
      if (ikind === ISSUE_UNCLOSED_MATH_BLOCK) {
        rustIssues[k] = {
          kind: 'unclosedMathBlock',
          delimiter: '$$',
          sourceStart: isStart,
          sourceEnd: isEnd,
          tex: decodePoolStr(stringsPtr, auxA, auxB),
        };
      } else if (ikind === ISSUE_UNCLOSED_CONTAINER) {
        rustIssues[k] = {
          kind: 'unclosedContainer',
          delimiter: ':::',
          containerName: CONTAINER_NAMES[auxA]!,
          containerId: auxB,
          sourceStart: isStart,
          sourceEnd: isEnd,
        };
      } else if (ikind === ISSUE_STRAY_FENCE) {
        rustIssues[k] = {
          kind: 'strayFence',
          delimiter: ':::',
          directiveName: DIRECTIVE_NAMES[auxA]!,
          sourceStart: isStart,
          sourceEnd: isEnd,
        };
      }
    }
    if (issues.length === 0) {
      for (let k = 0; k < rustIssues.length; k++) issues.push(rustIssues[k]!);
    } else {
      const eofIssues: ParseIssue[] = [];
      for (let k = 0; k < rustIssues.length; k++) {
        const it = rustIssues[k]!;
        if (it.kind === 'unclosedContainer') eofIssues.push(it);
        else issues.push(it);
      }
      issues.sort((a, b) => a.sourceStart - b.sourceStart);
      for (let k = 0; k < eofIssues.length; k++) issues.push(eofIssues[k]!);
    }
  }

  return { blocks, issues, contentsFlags };
}

/** Runs {@link parseBlocksWasm}, asserting full JSON parity against `fallback`
 *  when `POSTEXT_PARSE_CHECK=1` is enabled in tests. */
export function parseBlocksWasmChecked(
  markdown: string,
  options: ParseOptions | undefined,
  fallback: (md: string, opts?: ParseOptions) => { blocks: ContentBlock[]; issues: ParseIssue[] },
): WasmParseResult | null {
  const wasm = parseBlocksWasm(markdown, options);
  if (!wasm) return null;
  const checking = keptRunsCheck();
  if (checking) {
    const a = JSON.stringify({ blocks: wasm.blocks, issues: wasm.issues });
    const b = JSON.stringify(fallback(markdown, options));
    if (a !== b) checking.differ(`wasm:${markdown.slice(0, 80)}`, a, b);
  }
  return wasm;
}
