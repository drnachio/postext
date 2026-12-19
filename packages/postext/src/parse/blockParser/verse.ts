// Inline runs and verse: the bayts of a classical poem and the lines of a
// :::verse block.
// Part of parseBlocks (blockParser.ts), split out of it in #1276.
import type { ContentBlock, DirectiveAttrs, VerseLineInfo, VerseStanza, ContainerName, ParseIssue } from '../types.js';
import type { InlineFormatOptions } from '../inlineFormatting.js';
import { extractExerciseGaps, injectGapSpans, settleGapPlaceholders } from '../exerciseGaps.js';
import { protectCodeSpans, readEscapes, extractInlineChips, extractInlineFootnotes, extractInlineRefs, extractInlineSwatches, extractInlineTabs, bodyBreakSpans, parseInlineFormatting, replaceBodyBreaks, BODY_BREAK_MARK, injectChipSpans, injectFootnoteSpans, injectRefSpans, injectSwatchSpans, injectTabSpans, BREAK_PLACEHOLDER } from '../inlineFormatting.js';
import { extractInlineCitations, injectCitationSpans } from '../citations.js';
import { extractInlineMath, injectMathSpans } from '../inlineMath.js';
import { withChipSources, joinedLines, CONTAINER_CLOSE_RE, HEMISTICH_WIKI_RE } from '../blockParser.js';
import { buildBlockMapping } from '../sourceMapping.js';
import { parseDirectiveAttrs } from '../attrs.js';
import type { ParseState } from './parseState.js';
import { keptInlineRun, keptRunsCheck, type KeptReading } from './keptRuns.js';
import { markerEscapedLines } from './markerEscapes.js';
import { rewriteGfmLinks, gfmLinkSkips } from '../gfm/links.js';
import type { LinkDefinition } from '../gfm/types.js';

/** A run of inline Markdown read: its plain text, spans and source map. */
type InlineReading = { text: string; spans: ContentBlock['spans']; sourceMap: number[] };

/** What createVerseParsing takes from the pass. */
export interface VerseParsingDeps {
  markdown: string;
  issues: ParseIssue[];
  rawLines: string[];
  lineOffsets: number[];
  lineEndOffset: (k: number) => number;
  inExerciseText: () => boolean;
  parse: ParseState;
  /** How inline marks are read (`ParseOptions.plusUnderline`). */
  inline: InlineFormatOptions | undefined;
  /** `ParseOptions.editing`: paragraphs, list items and quotations keep
   *  their spaces and every forced break (`parse/editing.ts`). */
  editing?: boolean;
  /** Under `ParseOptions.gfm` (#1950): the text's link reference
   *  definitions. Reference links and autolinks are read as links. */
  linkDefs?: ReadonlyMap<string, LinkDefinition>;
  /** `ParseOptions.spaceBreaks` (#2431): the lines {@link breakingRun} is
   *  told end in two spaces or more end in a forced break. */
  spaceBreaks?: boolean;
}

/** `line` without the spaces and tabs that end it. */
function withoutEndSpaces(line: string): string {
  let b = line.length;
  while (b > 0 && (line.charCodeAt(b - 1) === 0x20 || line.charCodeAt(b - 1) === 0x09)) b--;
  return line.slice(0, b);
}

/** Whether source line `rawLine` (its `\r` off) ends in two spaces or
 *  more after some text: CommonMark's other hard line break (§6.7), when
 *  a line follows it in the block (#2431). */
export function endsInSpaceBreak(rawLine: string): boolean {
  const n = rawLine.length;
  if (n < 3 || rawLine.charCodeAt(n - 1) !== 0x20 || rawLine.charCodeAt(n - 2) !== 0x20) return false;
  let k = n - 3;
  while (k >= 0 && rawLine.charCodeAt(k) === 0x20) k--;
  return k >= 0 && rawLine.charCodeAt(k) !== 0x09;
}

/** Whether `raw` ends in an odd run of three backslashes or more: its
 *  text ends with a backslash, and no break follows (`readEscapes`). */
function closesWithBackslash(raw: string): boolean {
  let n = 0;
  while (n < raw.length && raw.charCodeAt(raw.length - 1 - n) === 0x5c) n++;
  return n >= 3 && (n & 1) === 1;
}

/** Where the single backslash that ends line `raw` stands (#1868), at or
 *  after `from` (where its text starts): -1 when it ends in none, or in
 *  two or more, which are text. */
function endingBackslash(raw: string, from: number): number {
  const at = raw.trimEnd().length - 1;
  return at >= from && raw.charCodeAt(at) === 0x5c && raw.charCodeAt(at - 1) !== 0x5c ? at : -1;
}

/** Single-pass check that `raw` matches `markdown[srcStart..srcEnd)` exactly
 *  and contains zero characters that any inline pass, escape handler, GFM
 *  autolink/reflink, directive, placeholder or whitespace normalizer can
 *  trigger on. Treats `:` as plain unless followed by `[A-Za-z:/]`. */
function isPlainInlineRun(
  markdown: string,
  raw: string,
  srcStart: number,
  srcEnd: number,
  keep: boolean,
  plusUnderline: boolean,
): boolean {
  const len = raw.length;
  if (len === 0 || len !== srcEnd - srcStart) return false;
  let prevSpace = false;
  for (let i = 0; i < len; i++) {
    const c = raw.charCodeAt(i);
    if (c !== markdown.charCodeAt(srcStart + i)) return false;
    if (c <= 0x20) {
      if (c === 0x20) {
        if (i === 0 || (!keep && (i === len - 1 || prevSpace))) return false;
        prevSpace = true;
      } else if (c >= 0x09 && c <= 0x0d && c !== 0x0b) {
        return false;
      } else {
        prevSpace = false;
      }
    } else {
      prevSpace = false;
      if (c < 0x80) {
        if (
          c === 0x24 || c === 0x2a || (plusUnderline && c === 0x2b) ||
          c === 0x3c || c === 0x40 || c === 0x5b || c === 0x5c ||
          c === 0x5e || c === 0x5f || c === 0x60 || c === 0x7b || c === 0x7e
        ) return false;
        if (c === 0x3a && i + 1 < len) {
          const nx = raw.charCodeAt(i + 1);
          if ((nx >= 0x41 && nx <= 0x5a) || (nx >= 0x61 && nx <= 0x7a) || nx === 0x3a || nx === 0x2f) return false;
        } else if (c === 0x5d && i + 1 < len && raw.charCodeAt(i + 1) === 0x28) {
          return false;
        }
      } else if (c === 0x2063 || c === 0x2064 || c === 0xfffc || (c >= 0xe100 && c <= 0xe27f)) {
        return false;
      }
    }
  }
  return true;
}

export function createVerseParsing(deps: VerseParsingDeps) {
  const {
    markdown, issues, rawLines, lineOffsets, lineEndOffset, inExerciseText, parse, inline, editing, linkDefs, spaceBreaks
  } = deps;
  // The definitions as part of the key of a kept reading: a reading made
  // before a definition changed is not taken again.
  const defsKey = linkDefs ? `g${[...linkDefs].map(([k, d]) => `${k}\u0001${d.url}`).join('\u0002')}` : '';
  /** The spans, plain text and source map of a run of inline Markdown
   *  (`raw`, whose source runs from `srcStart` to `srcEnd`): chips,
   *  footnote markers, references, citations, swatches, maths and the
   *  inline formatting, as a paragraph's text is read. With `hardBreaks`
   *  its forced line breaks (#620) become `BREAK_PLACEHOLDER` (see
   *  `replaceBodyBreaks`; `raw` joins its lines with a line feed after a
   *  line that ends in a backslash). Maths issues are reported once, by
   *  the reading with `report`. With `icons` the inline symbols
   *  (`:icon[…]{…}`, #1058) are read: a figure label's text. `quoted`:
   *  the run is a quotation's, whose lines open with a `>` in the source. */
  const inlineRun = (raw: string, srcStart: number, srcEnd: number, hardBreaks = false, report = true, icons = false, keep = false, quoted = false): InlineReading => {
    if (!hardBreaks && !quoted && isPlainInlineRun(markdown, raw, srcStart, srcEnd, keep, inline?.plusUnderline === true)) {
      const len = raw.length;
      const sourceMap = new Array<number>(len);
      for (let i = 0; i < len; i++) sourceMap[i] = srcStart + i;
      const fast: InlineReading = { text: raw, spans: [{ text: raw, bold: false, italic: false }], sourceMap };
      const checking = keptRunsCheck();
      if (checking) {
        const fresh = readInlineRun(raw, srcStart, srcEnd, hardBreaks, report, icons, inExerciseText(), keep, quoted);
        const a = JSON.stringify([fast, []]);
        const b = JSON.stringify([fresh.result, fresh.issues]);
        if (a !== b) checking.differ(`plain:${raw}`, a, b);
      }
      return fast;
    }
    // Kept by its text and how it is read (#1647): a keystroke reads one
    // paragraph anew, the others come back moved in the source.
    const exercise = inExerciseText();
    const how = `${hardBreaks ? 1 : 0}${report ? 1 : 0}${icons ? 1 : 0}${exercise ? 1 : 0}${inline?.plusUnderline ? 1 : 0}${keep ? 1 : ''}${quoted ? 'q' : ''}${defsKey}`;
    const sameSlice = raw.length === srcEnd - srcStart && markdown.startsWith(raw, srcStart);
    const key = sameSlice ? `${how}=\u0000${raw}` : `${how}!\u0000${raw}\u0000${markdown.slice(srcStart, srcEnd)}`;
    return keptInlineRun(key, srcStart, issues, () => readInlineRun(raw, srcStart, srcEnd, hardBreaks, report, icons, exercise, keep, quoted));
  };

  const readInlineRun = (raw: string, srcStart: number, srcEnd: number, hardBreaks: boolean, report: boolean, icons: boolean, exercise: boolean, keep: boolean, quoted: boolean): KeptReading<InlineReading> => {
    const reported: ParseIssue[] = [];
    // Reference links and autolinks (#1950), as inline links; the `[id]`
    // after a reference link's text prints nothing.
    let linkSkips: Array<readonly [number, number]> | undefined;
    if (linkDefs) {
      const rewritten = rewriteGfmLinks(raw, linkDefs);
      if (rewritten.hits.length > 0) {
        raw = rewritten.text;
        linkSkips = gfmLinkSkips(markdown, srcStart, srcEnd, linkDefs);
      }
    }
    // The answers of an exercise (`[[…]]`, #1225), read first so their
    // words are shielded from the later passes.
    const gapExtract = exercise ? extractExerciseGaps(readEscapes(protectCodeSpans(raw), true), srcStart) : undefined;
    if (gapExtract) raw = gapExtract.cleaned;
    const chipExtract = extractInlineChips(readEscapes(protectCodeSpans(raw), true), srcStart);
    const fnExtract = extractInlineFootnotes(chipExtract.cleaned, srcStart);
    const refExtract = extractInlineRefs(fnExtract.cleaned, srcStart);
    const citeExtract = extractInlineCitations(refExtract.cleaned, srcStart);
    const swExtract = extractInlineSwatches(citeExtract.cleaned, srcStart, { icons });
    const mathExtract = extractInlineMath(swExtract.cleaned, null, srcStart, srcEnd);
    if (report) reported.push(...mathExtract.issues);
    // Tabs (#622): `:tab` and tab characters, outside code and maths.
    const tabExtract = extractInlineTabs(mathExtract.cleaned);
    const formatted = hardBreaks
      ? bodyBreakSpans(parseInlineFormatting(replaceBodyBreaks(tabExtract.cleaned, BODY_BREAK_MARK, keep), inline))
      : parseInlineFormatting(tabExtract.cleaned, inline);
    const rawSpans = injectChipSpans(injectFootnoteSpans(injectRefSpans(injectCitationSpans(injectSwatchSpans(
      injectMathSpans(injectTabSpans(formatted, tabExtract.tabs), mathExtract.maths), swExtract.swatches), citeExtract.citations),
      refExtract.refs,
    ), fnExtract.markers), chipExtract.chips, inline);
    const spans = gapExtract && gapExtract.gaps.length > 0 ? injectGapSpans(rawSpans, gapExtract.gaps, inline) : rawSpans;
    const result = settleGapPlaceholders(withChipSources(markdown, joinedLines(markdown, buildBlockMapping(markdown, srcStart, srcEnd, spans, keep, quoted, linkSkips))));
    return { result, issues: reported };
  };

  /**
   * A block's lines (trimmed) read as one run of inline Markdown with its
   * forced line breaks (#620): joined with a space, or with a line feed
   * after a line that ends in a backslash, for `replaceBodyBreaks`. When
   * the block has a break, `literalBreaks` is the reading postext 1.22
   * made of it (every line joined with a space, the backslashes printed).
   * `lineFeedAfter`: a line feed follows the block's last line. `quoted`:
   * the lines are a quotation's. `spaced`: under `spaceBreaks` (#2431),
   * which lines ended in two spaces or more in the source (see
   * {@link endsInSpaceBreak}); such a line, when another follows it,
   * breaks as one ending in a backslash does (the source map gives the
   * break the place of those spaces).
   */
  const breakingRun = (written: readonly string[], srcStart: number, srcEnd: number, lineFeedAfter = false, quoted = false, spaced?: readonly boolean[]): ReturnType<typeof inlineRun> & { literalBreaks?: ContentBlock['literalBreaks'] } => {
    // A backslash before the block marker a line begins with sets the
    // marker as text (#1795).
    const lines = markerEscapedLines(written);
    let raw = '';
    let broke = false;
    lines.forEach((l, k) => {
      if (k > 0) raw += broke ? '\n' : ' ';
      const spaceBreak = spaceBreaks === true && spaced?.[k] === true && k < lines.length - 1 && !l.trimEnd().endsWith('\\');
      raw += spaceBreak ? `${withoutEndSpaces(l)}\\` : l;
      broke = spaceBreak || l.endsWith('\\');
    });
    // The editing layout (#1788): a backslash that ends the last line,
    // with a line feed after it in the source, is a forced break too.
    // Not after three or more that end the text with a backslash (#1801).
    if (editing && lineFeedAfter && raw.endsWith('\\') && !closesWithBackslash(raw)) raw += '\n';
    if (!raw.includes('\\')) return inlineRun(raw, srcStart, srcEnd, false, true, false, editing, quoted);
    const mapping = inlineRun(raw, srcStart, srcEnd, true, true, false, editing, quoted);
    if (!mapping.text.includes(BREAK_PLACEHOLDER)) return mapping;
    const literal = inlineRun(written.join(' '), srcStart, srcEnd, false, false, false, false, quoted);
    return { ...mapping, literalBreaks: { text: literal.text, spans: literal.spans, sourceMap: literal.sourceMap } };
  };

  /** Poems in the line layout read so far (`VerseStanza.poem`). */
  let poemCount = 0;

  /**
   * A `:::verse` poem whose fence is line `start` (#378, #620), up to the
   * closing `:::` (an unclosed poem runs to the end of the text). The fence's
   * `layout` picks how its lines are read: `bayt` (see {@link parseBayts}),
   * `lines` (see {@link parseVerseLines}), or, unset or `auto`, `bayt` when
   * any line carries a hemistich separator (`||`, a spaced `\\`) and
   * `lines` otherwise.
   */
  const parseVerse = (start: number, attrsRaw: string): { blocks: ContentBlock[]; next: number } => {
    const attrs = parseDirectiveAttrs(attrsRaw);
    let end = start + 1;
    while (end < rawLines.length && !CONTAINER_CLOSE_RE.test(rawLines[end]!.trim())) end++;
    const layout = attrs.layout?.trim().toLowerCase();
    const separated = rawLines.slice(start + 1, end).some((raw) => raw.includes('||') || HEMISTICH_WIKI_RE.test(raw));
    if (layout === 'bayt' || (layout !== 'lines' && separated)) return parseBayts(start, end, attrs);
    return parseVerseLines(start, end, attrs, layout !== 'lines');
  };

  /**
   * A poem in the bayt layout (#378): every non-blank line is a bayt, its
   * two hemistichs split at the first `||` (or a `\\` with a space on
   * each side, the Wikisource markup); a line without one is a single
   * hemistich. The poem is one paragraph block (`ContentBlock.verse`) whose
   * text joins the hemistichs with a tab and the bayts with a line feed;
   * each hemistich is read as inline Markdown on its own, and the tab maps
   * to the separator in the source, the line feed to the line's end. A
   * poem with no line is dropped.
   */
  const parseBayts = (start: number, end: number, attrs: DirectiveAttrs): { blocks: ContentBlock[]; next: number } => {
    let text = '';
    const spans: ContentBlock['spans'] = [];
    const sourceMap: number[] = [];
    const sep = (ch: string, at: number) => {
      text += ch;
      spans.push({ text: ch, bold: false, italic: false });
      sourceMap.push(at);
    };
    const hemistich = (from: number, to: number) => {
      const raw = markdown.slice(from, to);
      const lead = raw.length - raw.trimStart().length;
      const body = raw.trim();
      if (body === '') return;
      const run = inlineRun(body, from + lead, from + lead + body.length);
      text += run.text;
      spans.push(...run.spans);
      sourceMap.push(...run.sourceMap);
    };
    let lastLine = start;
    for (let k = start + 1; k < end; k++) {
      const raw = rawLines[k]!;
      if (raw.trim() === '') continue;
      if (text !== '') sep('\n', lineOffsets[k]! - 1);
      const lineStart = lineOffsets[k]!;
      const bar = raw.indexOf('||');
      const wiki = bar < 0 ? HEMISTICH_WIKI_RE.exec(raw) : null;
      const cut = bar >= 0 ? bar : wiki ? wiki.index + 1 : -1;
      if (cut >= 0) {
        hemistich(lineStart, lineStart + cut);
        sep('\t', lineStart + cut);
        hemistich(lineStart + cut + 2, lineStart + raw.length);
      } else {
        hemistich(lineStart, lineStart + raw.length);
      }
      lastLine = k;
    }
    const closed = end < rawLines.length;
    const next = closed ? end + 1 : end;
    if (text === '') return { blocks: [], next };
    return {
      blocks: [{
        type: 'paragraph',
        text,
        spans,
        verse: { attrs },
        sourceStart: lineOffsets[start]!,
        sourceEnd: closed ? lineEndOffset(end) : lineEndOffset(lastLine),
        sourceMap,
      }],
      next,
    };
  };

  /**
   * A poem in the line layout (#620): every non-blank line is a line of
   * verse, read as inline Markdown on its own; a run of blank lines ends a
   * stanza. Each stanza is a paragraph block (`VerseInfo.stanza`) whose text
   * joins its lines with a line feed, mapped to the source's line end. A
   * line's leading whitespace is its indent (`VerseLineInfo.indent`), kept
   * out of the text; a line written `+ …` is a stepped line. With
   * `keepSpaces` on the fence, a run of two or more spaces inside a line (a
   * caesura) is kept as a fixed space of its width. The first stanza opens
   * on the fence line, the last closes on the closing fence.
   *
   * A single backslash that ends a line (#1868) ends it, as a forced break
   * ends a line of a paragraph, and is not printed; a line that holds only
   * that backslash is an empty line of the stanza (`VerseLineInfo.empty`),
   * a line without text and with its place: the backslash's. The line
   * feed after a line so ended maps to its backslash, where the caret
   * after the line's text stands, and so does the end of the text of a
   * stanza whose last line is so ended (`ContentBlock.breakEnd`): the
   * stanza's range still holds its lines, and the last one's runs to the
   * closing fence (#1875). Two or more backslashes are text, as ever.
   */
  const parseVerseLines = (start: number, end: number, attrs: DirectiveAttrs, auto: boolean): { blocks: ContentBlock[]; next: number } => {
    const closed = end < rawLines.length;
    const next = closed ? end + 1 : end;
    const keepSpaces = attrs.keepSpaces !== undefined && attrs.keepSpaces.trim().toLowerCase() !== 'false';
    // The stanzas, as runs of source line indices.
    const groups: number[][] = [];
    let run: number[] = [];
    for (let k = start + 1; k < end; k++) {
      if (rawLines[k]!.trim() === '') {
        if (run.length > 0) groups.push(run);
        run = [];
      } else {
        run.push(k);
      }
    }
    if (run.length > 0) groups.push(run);
    interface Stanza { text: string; spans: ContentBlock['spans']; sourceMap: number[]; lines: VerseLineInfo[]; from: number; to: number; end?: number }
    const stanzas: Stanza[] = [];
    for (const rows of groups) {
      const st: Stanza = { text: '', spans: [], sourceMap: [], lines: [], from: rows[0]!, to: rows[0]! };
      /** Where the backslash that ends the line before stands (#1868), or
       *  -1: its line feed ends it. */
      let lineEnd = -1;
      for (const k of rows) {
        const raw = rawLines[k]!;
        const lineStart = lineOffsets[k]!;
        let p = 0;
        let indent = 0;
        for (; p < raw.length; p++) {
          const c = raw[p];
          if (c === ' ') indent += 1;
          else if (c === '\t') indent += 4;
          else if (c === '\u3000') indent += 2;
          else break;
        }
        let stepped = false;
        // `\+ …`: a line that opens with a plus sign, not a stepped one.
        if (raw[p] === '\\' && raw[p + 1] === '+') p++;
        else if (raw[p] === '+' && (raw[p + 1] === ' ' || raw[p + 1] === '\t')) {
          stepped = true;
          p++;
          while (raw[p] === ' ' || raw[p] === '\t') p++;
        }
        // A single backslash that ends the line ends it (#1868).
        const ended = endingBackslash(raw, p);
        const bodyEnd = ended >= 0 ? Math.max(p, raw.slice(0, ended).trimEnd().length) : raw.trimEnd().length;
        // The line's pieces of text, and the caesura gaps between them.
        const pieces: { from: number; to: number; gap: boolean }[] = [];
        if (keepSpaces) {
          const gapRe = / {2,}/g;
          let at = p;
          for (let m = gapRe.exec(raw); m && m.index < bodyEnd; m = gapRe.exec(raw)) {
            if (m.index < p) continue;
            if (m.index > at) pieces.push({ from: at, to: m.index, gap: false });
            pieces.push({ from: m.index, to: m.index + m[0].length, gap: true });
            at = m.index + m[0].length;
          }
          if (at < bodyEnd) pieces.push({ from: at, to: bodyEnd, gap: false });
        } else if (p < bodyEnd) {
          pieces.push({ from: p, to: bodyEnd, gap: false });
        }
        let text = '';
        const spans: ContentBlock['spans'] = [];
        const sourceMap: number[] = [];
        for (const piece of pieces) {
          if (piece.gap) {
            if (text === '') continue;
            const width = piece.to - piece.from;
            text += ' '.repeat(width);
            spans.push({ text: ' '.repeat(width), bold: false, italic: false, fixedSpace: true });
            for (let c = piece.from; c < piece.to; c++) sourceMap.push(lineStart + c);
            continue;
          }
          const r = inlineRun(raw.slice(piece.from, piece.to), lineStart + piece.from, lineStart + piece.to);
          text += r.text;
          spans.push(...r.spans);
          sourceMap.push(...r.sourceMap);
        }
        // A line without text is no line, unless a backslash ends it: an
        // empty line (#1868).
        const empty = text.trim() === '';
        if (empty && ended < 0) continue;
        if (empty) {
          text = '';
          spans.length = 0;
          sourceMap.length = 0;
        } else if (editing) {
          // The editing layout (#1860): the spaces typed at the line's end
          // are its text, each with its place; they end the line, which its
          // line feed (or its backslash, #1868) breaks, and are no forced
          // break and no markup.
          let typed = bodyEnd;
          while (raw.charCodeAt(typed) === 0x20) typed++;
          if (typed > bodyEnd) {
            const spaces = ' '.repeat(typed - bodyEnd);
            text += spaces;
            spans.push({ text: spaces, bold: false, italic: false });
            for (let c = bodyEnd; c < typed; c++) sourceMap.push(lineStart + c);
          }
        }
        if (st.lines.length > 0) {
          st.text += '\n';
          st.spans.push({ text: '\n', bold: false, italic: false });
          st.sourceMap.push(lineEnd >= 0 ? lineEnd : lineStart - 1);
        }
        st.text += text;
        st.spans.push(...spans);
        st.sourceMap.push(...sourceMap);
        st.lines.push({ indent, ...(stepped ? { stepped: true as const } : {}), ...(empty ? { empty: true as const } : {}) });
        st.to = k;
        lineEnd = ended >= 0 ? lineStart + ended : -1;
        st.end = ended >= 0 ? lineEnd : undefined;
      }
      if (st.lines.length > 0) stanzas.push(st);
    }
    if (stanzas.length === 0) return { blocks: [], next };
    const poem = poemCount++;
    let firstLine = 0;
    const blocks = stanzas.map((st, index): ContentBlock => {
      const last = index === stanzas.length - 1;
      const stanza: VerseStanza = { poem, index, last, firstLine, lines: st.lines, ...(auto ? { auto: true as const } : {}) };
      firstLine += st.lines.length;
      return {
        type: 'paragraph',
        text: st.text,
        spans: st.spans,
        verse: { attrs, stanza },
        sourceStart: index === 0 ? lineOffsets[start]! : lineOffsets[st.from]!,
        sourceEnd: last && closed ? lineEndOffset(end) : lineEndOffset(st.to),
        sourceMap: st.sourceMap,
        ...(st.end !== undefined ? { breakEnd: st.end } : {}),
        ...(editing && (/ \n| $/.test(st.text) || st.lines.some((l) => l.empty)) ? { editing: true as const } : {}),
      };
    });
    return { blocks, next };
  };

  // Open fenced containers, innermost last. Each entry remembers what it
  // needs to emit the matching `containerEnd` (or an `unclosedContainer`
  // issue pointing at the opening line when EOF arrives first).
  // A composed page's entry (#854) records how many colons opened it: only
  // a bare fence of as many closes it, never a bare `:::`.
  const containerStack: { id: number; name: ContainerName; sourceStart: number; sourceEnd: number; colons?: number; slot?: string; module?: string }[] = [];
  /** The open composed page's fence, and what its modules (#1062) took:
   *  the names, and how many of each template. */
  parse.pageFence = undefined;
  parse.moduleNames = new Set<string>();
  parse.moduleCounts = new Map<string, number>();
  parse.nextContainerId = 1;
  /** Composed page fences read so far (`ComposedPageFence.fenceIndex`). */
  parse.pageFences = 0;
  /** Comic fences read so far (`ComicPageSource.fenceIndex`, #885). */
  parse.comicFences = 0;
  return {
    inlineRun, breakingRun, parseVerse, containerStack
  };
}
