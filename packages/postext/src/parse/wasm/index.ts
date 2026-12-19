/**
 * JavaScript bridge to the Rust Enriched-Markdown parser (`rust/crates/parse`,
 * exported from the unified `postext-wasm` module, #2407).
 */

import type { NativeParsedChapter } from '../../knuthPlass/wasm/engine.js';
import type { ContentBlock, InlineSpan, ParseIssue, ParseOptions } from '../types.js';
import { trimLine } from '../edges.js';
import { createVerseParsing, endsInSpaceBreak } from '../blockParser/verse.js';
import type { ParseState } from '../blockParser/parseState.js';
import { keptRunsCheck } from '../blockParser/keptRuns.js';
import {
  ATTR_STRIDE,
  BFLAG_CONTINUES_PARA,
  BFLAG_GFM_BREAK,
  BFLAG_HAS_ATTR_SOURCES,
  BFLAG_HAS_FN_DEF,
  BFLAG_HAS_SLOT,
  BFLAG_HAS_START_NUMBER,
  BFLAG_LINE_FEED_AFTER,
  BFLAG_LIST_DEPTH_SHIFT,
  BFLAG_LIST_KIND_SHIFT,
  BFLAG_MULTILINE,
  BFLAG_PLAIN_IDENTITY,
  BFLAG_TASK_CHECKED,
  BFLAG_TEXT_IN_POOL,
  BFLAG_TS_INLINE,
  BLK_BLOCKQUOTE,
  BLK_CONTAINER_END,
  BLK_CONTAINER_START,
  BLK_DIRECTIVE,
  BLK_HEADING,
  BLK_LIST_ITEM,
  BLK_MATH_DISPLAY,
  BLK_PARAGRAPH,
  BLK_RESOURCE,
  BLK_VERSE_BAYT,
  BLOCK_STRIDE,
  CONTAINER_NAMES,
  DIRECTIVE_NAMES,
  ISSUE_STRAY_FENCE,
  ISSUE_STRIDE,
  ISSUE_UNCLOSED_CONTAINER,
  ISSUE_UNCLOSED_MATH_BLOCK,
  LIST_KINDS,
  OPT_EDITING,
  OPT_INDENTED_CODE,
  bindBufferView,
  decodePoolStr,
  encodeOptions,
  encoder,
  getExports,
  makeIdentityMap,
  refreshViews,
  stats,
  u32View,
  u8View,
} from './abi.js';
import {
  decodeContainerAttrs,
  decodeDirectiveAttrs,
  decodeHeadingAttrs,
  decodeRustSpans,
  parseHeadingInlineTs,
} from './decode.js';

export {
  CF_HAS_BACKTICK,
  CF_HAS_CONTAINER_ID,
  CF_HAS_DIR_OR_LANG,
  CF_HAS_FOOTNOTE_DEF,
  CF_HAS_GLOSSARY,
  CF_HAS_HEADING,
  CF_HAS_INDEX,
  CF_HAS_MATH_DISPLAY,
  CF_HAS_QUOTES,
  CF_HAS_RESOURCE,
  CF_HAS_SOLUTIONS,
  CF_HAS_TOC,
  CF_HAS_VERSE,
  getParseWasmStats,
  resetParseWasmStats,
  useWasmMarkdownParser,
  type ParseWasmStats,
} from './abi.js';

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
  return decodeParsedArena(
    markdown,
    options,
    u32View[mb]!,
    u32View[mb + 1]!,
    u32View[mb + 2]!,
    u32View[mb + 4]!,
    u32View[mb + 6]!,
    u32View[mb + 8]!,
    u32View[mb + 9]!,
    u32View[mb + 10]!,
    u32View[mb + 12]!,
    u32View[mb + 13]!,
    u32View[mb + 14]!,
  );
}

/** Decodes a chapter parsed in parallel by the native Rayon batch parser. */
export function decodeNativeParsedChapter(
  markdown: string,
  options: ParseOptions | undefined,
  ch: NativeParsedChapter,
): WasmParseResult {
  bindBufferView(ch.blocks.buffer as ArrayBuffer);
  return decodeParsedArena(
    markdown,
    options,
    ch.blocks.byteOffset,
    ch.blocks.length / BLOCK_STRIDE,
    ch.spans.byteOffset,
    ch.attrs.byteOffset,
    ch.smap.byteOffset,
    ch.issues.byteOffset,
    ch.issues.length / ISSUE_STRIDE,
    ch.strings.byteOffset,
    ch.contentsFlags,
    ch.rustInline,
    ch.tsInline,
  );
}

function decodeParsedArena(
  markdown: string,
  options: ParseOptions | undefined,
  blocksPtr: number,
  blockCount: number,
  spansPtr: number,
  attrsPtr: number,
  smapPtr: number,
  issuesPtr: number,
  issueCount: number,
  stringsPtr: number,
  contentsFlags: number,
  rustInline: number,
  tsInline: number,
): WasmParseResult {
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

  const inlineOpts = options?.plusUnderline ? { plusUnderline: true as const } : undefined;
  let breakingRun: ReturnType<typeof createVerseParsing>['breakingRun'] | undefined;
  // Two spaces ending a line break it (#2431): the lines are read here.
  const spaceBreaks = options?.gfm === true && options.spaceBreaks === true;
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
        spaceBreaks,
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
        let spaced: boolean[] | undefined;
        if ((flags & BFLAG_MULTILINE) !== 0) {
          const raw = markdown.slice(srcStart, srcEnd).split('\n');
          paraLines = new Array<string>(raw.length);
          if (spaceBreaks) spaced = new Array<boolean>(raw.length);
          for (let k = 0; k < raw.length; k++) {
            const r = raw[k]!;
            const line = r.endsWith('\r') ? r.slice(0, -1) : r;
            paraLines[k] = trimLine(line);
            if (spaced) spaced[k] = endsInSpaceBreak(line);
          }
        } else {
          paraLines = [markdown.slice(textA, textB)];
        }
        const mapping = getBreakingRun()(paraLines, srcStart, srcEnd, (flags & BFLAG_LINE_FEED_AFTER) !== 0, false, spaced);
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
      const spaced = spaceBreaks ? new Array<boolean>(raw.length) : undefined;
      for (let k = 0; k < raw.length; k++) {
        const r = raw[k]!;
        const line = r.endsWith('\r') ? r.slice(0, -1) : r;
        quoteLines[k] = trimLine(line).replace(/^>[ \t\u3000]?/, '');
        if (spaced) spaced[k] = endsInSpaceBreak(line);
      }
      const mapping = getBreakingRun()(quoteLines, srcStart, srcEnd, (flags & BFLAG_LINE_FEED_AFTER) !== 0, true, spaced);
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
