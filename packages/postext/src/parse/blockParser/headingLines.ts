// Heading lines: level, attributes, numbering and title breaks.
// Part of parseBlocks (blockParser.ts), split out of its loop in #1276.
import type { LineScan, StepJump } from './lineScan.js';
import type { ParseState } from './parseState.js';
import type { ContentBlock, ParseIssue, BlockSlot } from '../types.js';
import type { InlineFormatOptions } from '../inlineFormatting.js';
import { HEADING_RE, HEADING_ATTRS_RE, headingAttrTokens, withChipSources } from '../blockParser.js';
import { parseDirectiveAttrs } from '../attrs.js';
import { TITLE_BREAK_RE, BREAK_PLACEHOLDER, extractInlineChips, protectCodeSpans, readEscapes, extractInlineRefs, extractInlineSwatches, injectChipSpans, injectRefSpans, injectSwatchSpans, trimSpans, parseInlineFormatting, titleBreakIndices } from '../inlineFormatting.js';
import { extractInlineMath, injectMathSpans, fixMathSourceMap } from '../inlineMath.js';
import { buildBlockMapping } from '../sourceMapping.js';
import { keepsSpaces } from '../editing.js';
import { typedStart, trimLineStart } from '../edges.js';
import { markerEscaped } from './markerEscapes.js';

/** What createHeadingLines takes from around the loop. */
export interface HeadingLinesDeps {
  markdown: string;
  parse: ParseState;
  blocks: ContentBlock[];
  issues: ParseIssue[];
  lineOffsets: number[];
  lineEndOffset: (k: number) => number;
  scopeSlot: (slot: BlockSlot | undefined) => BlockSlot | undefined;
  /** How inline marks are read (`ParseOptions.plusUnderline`). */
  inline: InlineFormatOptions | undefined;
  /** `ParseOptions.editing`: the title keeps its spaces (`parse/editing.ts`). */
  editing?: boolean;
}

export function createHeadingLines(deps: HeadingLinesDeps) {
  const {
    markdown, parse, blocks, issues, lineOffsets, lineEndOffset, scopeSlot, inline, editing
  } = deps;
  /** Reads a heading line; `continue` once it is read. */
  const parseHeadingLine = (lineScan: LineScan): StepJump => {
    const {
      line, trimmed
    } = lineScan;
    // Heading
    const headingLine = editing ? trimLineStart(line) : trimmed;
    const headingMatch = headingLine.match(HEADING_RE);
    if (headingMatch) {
      // The title: what follows the hashes and their one space. More
      // spaces there are indentation in print and typed text in the
      // editing layout; any other space is the title's (#1805).
      const afterMarker = headingLine.slice(headingMatch[1]!.length + 1);
      const lead = editing ? typedStart(afterMarker) : afterMarker.length - trimLineStart(afterMarker).length;
      let headingRawContent = afterMarker.slice(lead);
      const srcStart = lineOffsets[parse.i]!;
      let srcEnd = lineEndOffset(parse.i);
      // Absolute offset of the first content char (after the `# `).
      const prefixLen = line.length - trimLineStart(line).length + headingMatch[1]!.length + 1 + lead;
      const contentAbsStart = srcStart + prefixLen;
      // Trailing `{key="value" …}` heading attributes. Stripped from the
      // heading text before inline processing, and the block's source range
      // is shortened to the visible content so `sourceMap` stays aligned
      // (the map is a greedy plain-char → source walk bounded by `srcEnd`).
      let attrs: ReturnType<typeof parseDirectiveAttrs> | undefined;
      let attrSources: Record<string, { start: number; end: number }> | undefined;
      let headingSlot: BlockSlot | undefined;
      const attrsMatch = headingRawContent.match(HEADING_ATTRS_RE);
      const tokens = attrsMatch && attrsMatch.index !== undefined
        ? headingAttrTokens(attrsMatch[1]!, attrsMatch[0][0] !== '{')
        : undefined;
      if (attrsMatch && attrsMatch.index !== undefined && tokens) {
        const read = tokens.filter((t) => !t.invalidKey);
        if (read.length > 0) attrs = Object.fromEntries(read.map((t) => [t.key, t.value]));
        // Match the Rust reader. Flags point to their spelling and the
        // last occurrence of a key supplies both the value and the range.
        const attrsAbsStart = contentAbsStart + attrsMatch.index + attrsMatch[0].indexOf('{') + 1;
        for (const t of read) {
          attrSources ??= {};
          attrSources[t.key] = {
            start: attrsAbsStart + (t.valueStart ?? t.start),
            end: attrsAbsStart + (t.valueEnd ?? t.end),
          };
        }
        // `# Title {slot="titulo"}` (#854).
        const slotToken = read.filter((t) => t.key === 'slot').pop();
        if (slotToken && slotToken.value.trim() !== '') {
          headingSlot = scopeSlot({
            name: slotToken.value.trim(),
            sourceStart: attrsAbsStart + (slotToken.valueStart ?? slotToken.start),
            sourceEnd: attrsAbsStart + (slotToken.valueEnd ?? slotToken.end),
          });
        }
        // In the editing layout the block takes one space before its `{`
        // as the separator; the spaces before that one were typed at the
        // title's end and are the title's (#1856), as in a heading without
        // attributes.
        const separator = attrsMatch[0].indexOf('{');
        headingRawContent = headingRawContent.slice(0, attrsMatch.index + (editing && separator > 1 ? separator - 1 : 0));
        srcEnd = contentAbsStart + headingRawContent.length;
      }
      // `\\` marks a forced line break in the title (see BREAK_PLACEHOLDER).
      // In the editing layout the spaces after it past the first are typed
      // text (#1809).
      headingRawContent = editing
        ? headingRawContent.replace(TITLE_BREAK_RE, (m: string) => BREAK_PLACEHOLDER + ' '.repeat(Math.max(0, m.length - m.indexOf('\\') - 3)))
        : headingRawContent.replace(TITLE_BREAK_RE, BREAK_PLACEHOLDER);
      // A backslash before a block marker the title begins with (`# \# x`)
      // sets the marker as text, as at the start of a paragraph (#1795).
      headingRawContent = markerEscaped(headingRawContent);
      // Inline pre-passes run refs -> math -> formatting so a ref's `text="…"`
      // attribute is shielded from the later math/formatting scanners.
      // Chips run first, as in a paragraph (#1100): their words are shielded
      // from the later passes.
      const chipExtract = extractInlineChips(readEscapes(protectCodeSpans(headingRawContent)), contentAbsStart);
      const refExtract = extractInlineRefs(chipExtract.cleaned, contentAbsStart);
      const swExtract = extractInlineSwatches(refExtract.cleaned, contentAbsStart);
      const { cleaned, maths, issues: mathIssues } = extractInlineMath(
        swExtract.cleaned,
        null,
        contentAbsStart,
        srcEnd,
      );
      issues.push(...mathIssues);
      // Inline marks become runs, as in a paragraph (EF-122); the text is
      // the title with its markers dropped, trimmed. A configuration with
      // `headings.inlineMarks: false` sets them plain again
      // (`plainHeadingBlocks`).
      const rawSpans = injectChipSpans(injectRefSpans(injectSwatchSpans(
        injectMathSpans(editing ? parseInlineFormatting(cleaned, inline) : trimSpans(parseInlineFormatting(cleaned, inline)), maths), swExtract.swatches),
        refExtract.refs,
      ), chipExtract.chips, inline);
      // Mapped from the title's first character, not from the line's: a
      // title that begins with a hash (`# \# x`, `# #1`) is not the
      // heading's own marker.
      const mapping = withChipSources(markdown, buildBlockMapping(markdown, contentAbsStart, srcEnd, rawSpans, editing));
      fixMathSourceMap(markdown, mapping.text, mapping.spans, mapping.sourceMap);
      const titleBreaks = titleBreakIndices(mapping.text);
      blocks.push({
        type: 'heading',
        text: mapping.text,
        spans: mapping.spans.length > 0 ? mapping.spans : [{ text: '', bold: false, italic: false }],
        level: headingMatch[1]!.length,
        ...(attrs ? { attrs } : {}),
        ...(attrSources ? { attrSources } : {}),
        ...(titleBreaks.length > 0 ? { titleBreaks } : {}),
        ...(headingSlot ? { slot: headingSlot } : {}),
        ...(editing && (keepsSpaces(mapping.text) || mapping.text.includes(BREAK_PLACEHOLDER)) ? { editing: true as const } : {}),
        sourceStart: srcStart,
        sourceEnd: srcEnd,
        sourceMap: mapping.sourceMap,
      });
      parse.i++;
      return 'continue';
    }
  };
  return { parseHeadingLine };
}
