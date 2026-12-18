/**
 * Attribute, span, and heading-inline decoders for `rust/crates/parse` output buffers.
 */

import type { SourceRange } from '../../composed/types.js';
import type { BlockSlot, DirectiveAttrs, InlineRuby, InlineSpan, ParseIssue } from '../types.js';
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
} from '../inlineFormatting.js';
import { extractInlineMath, fixMathSourceMap, injectMathSpans } from '../inlineMath.js';
import { buildBlockMapping } from '../sourceMapping.js';
import { markerEscaped } from '../blockParser/markerEscapes.js';
import { withChipSources } from '../blockParser.js';
import {
  AFLAG_FLAG,
  AFLAG_IS_ID_SHORTHAND,
  AFLAG_IS_SLOT,
  AFLAG_QUOTED,
  ATTR_STRIDE,
  SFLAG_BOLD,
  SFLAG_ITALIC,
  SFLAG_RUBY,
  SFLAG_RUBY_GROUP,
  SFLAG_RUBY_RT_IN_POOL,
  SFLAG_SEP_NL,
  SFLAG_SEP_TAB,
  SFLAG_TEXT_IN_POOL,
  SPAN_STRIDE,
  decodePoolStr,
  u32View,
} from './abi.js';

export function decodeDirectiveAttrs(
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

export function decodeContainerAttrs(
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

export function decodeHeadingAttrs(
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

export function decodeRustSpans(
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

export function parseHeadingInlineTs(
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
