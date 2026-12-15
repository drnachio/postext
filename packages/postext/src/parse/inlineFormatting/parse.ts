// parseInlineFormatting and stripInlineFormatting: a run of text to styled
// spans, or to plain text (#1276: split out of inlineFormatting.ts).
import { stripOrientationMarks, markOrientation, applyOrientationMarks } from '../orientationMarks.js';
import type { InlineSpan, InlineLink } from '../types.js';
import type { GlossaryUseMark } from '../../types/structure/glossary.js';
import { stripAnnotations, type QueuedAnnotation, markAnnotations, applyAnnotationMarks } from '../annotations.js';
import { dataRanges } from './breaks.js';
import { replaceLinkSyntax, LINK_OPEN, LINK_CLOSE, stripNonEmphasisFormatting } from './links.js';
import { readEscapes } from './escapes.js';
import { MARKUP_BOUNDARY, restoreEscapes, replaceMarkSyntax, protectEscapes, INLINE_SMALLCAPS_RE, unescapeBrackets, UNDERSCORE_BOLD_RE, UNDERSCORE_ITALIC_RE, SUPERSCRIPT_RE, SUBSCRIPT_RE, ESCAPE_BASE, MARK_OPEN, MARK_CLOSE, splitScriptSpans, underscores, underscoresClose, markSmallCaps, ESCAPED_RE, applySmallCapsMarks, dropMarkupBoundaries, starsOpen, starsClose, STRIKE_OPEN, STRIKE_CLOSE, markStrikethrough, UNDERLINE_OPEN, UNDERLINE_CLOSE, markUnderline, markUnderlineDirective, type InlineFormatOptions } from './markup.js';

const STAR_BOLD_RE = new RegExp(`${starsOpen(2)}(.+?)${starsClose(2)}`, 'gu');
const STAR_ITALIC_RE = new RegExp(`${starsOpen(1)}(.+?)${starsClose(1)}`, 'gu');
// Triple markers (bold+italic) first, then double (bold) — longest first.
// Hoisted once at module load (#2160); callers reset `lastIndex = 0` before
// each non-re-entrant exec loop.
const BOLD_RE = new RegExp(
  `${starsOpen(3)}(.+?)${starsClose(3)}|${underscores(3)}(.+?)${underscoresClose(3)}|${starsOpen(2)}(.+?)${starsClose(2)}|${underscores(2)}(.+?)${underscoresClose(2)}`,
  'gu',
);
const ITALIC_RE = new RegExp(`${starsOpen(1)}(.+?)${starsClose(1)}|${underscores(1)}(.+?)${underscoresClose(1)}`, 'gu');

/** Whether `text` contains any character that any pass of
 *  {@link parseInlineFormatting} or {@link stripInlineFormatting} can react
 *  to: emphasis/script/code/escape/link/directive/annotation delimiters or
 *  private-use placeholders/marks (U+E100–U+E27F). When false, the text is
 *  guaranteed to pass through every stage unchanged (#2160). */
function hasInlineMarkupChars(text: string, plusUnderline: boolean): boolean {
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (
      c === 0x2a /* * */ || c === 0x5f /* _ */ || c === 0x5c /* \ */ ||
      c === 0x7e /* ~ */ || c === 0x5e /* ^ */ || c === 0x60 /* ` */ ||
      c === 0x5b /* [ */ || c === 0x7b /* { */ ||
      (plusUnderline && c === 0x2b /* + */) ||
      (c >= 0xe100 && c <= 0xe27f)
    ) {
      return true;
    }
  }
  return false;
}

/** The text {@link parseInlineFormatting} sets, without its spans: each
 *  mark taken out leaves a {@link MARKUP_BOUNDARY}, as the parser's own
 *  marks and span splits do, so an `_` next to bold, a link or code opens
 *  emphasis in a heading as it does in a paragraph. `options` as
 *  {@link parseInlineFormatting} takes them. */
export function stripInlineFormatting(text: string, options?: InlineFormatOptions): string {
  if (!hasInlineMarkupChars(text, options?.plusUnderline === true)) return text.trim();
  const b = MARKUP_BOUNDARY;
  const wrap = (_: string, inner: string): string => b + inner + b;
  const around = (inner: string): string => b + inner + b;
  const struck = markStrikethrough(stripOrientationMarks(replaceLinkSyntax(replaceLinkSyntax(stripAnnotations(replaceMarkSyntax(markUnderlineDirective(protectEscapes(readEscapes(text)), around), around), b), true, () => b), false, (label) => b + label + b), b), around);
  return restoreEscapes((options?.plusUnderline ? markUnderline(struck, around) : struck) // strikethrough (before the subscripts) and underline
    .replace(INLINE_SMALLCAPS_RE, (_, inner: string) => b + unescapeBrackets(inner) + b) // small caps
    .replace(/`(.+?)`/g, wrap)               // inline code
    .replace(STAR_BOLD_RE, wrap)              // bold
    .replace(UNDERSCORE_BOLD_RE, wrap)        // bold alt
    .replace(STAR_ITALIC_RE, wrap)            // italic
    .replace(UNDERSCORE_ITALIC_RE, wrap)      // italic alt
    .replace(SUPERSCRIPT_RE, '$1')           // superscript
    .replace(SUBSCRIPT_RE, '$1')             // subscript
    .split(b).join('')
    .trim());
}

/**
 * `\$` sets a dollar sign. In the body the maths pass unescapes it; in a
 * snippet (a table cell, a caption, a note), whose maths is read after
 * this pass (#541), and in a chip's label, which takes no maths, it is
 * protected like the other escapes and restored in the spans (EF-151). Inside inline code the pair is already
 * protected and prints as written. A link destination and a directive's
 * attributes are left alone: `linkHref` reads the destination's escapes
 * itself, and a ref's `text="…"` prints as written, as in the body.
 */
const DOLLAR_ESCAPE_RE = /\\\$/g;
const DOLLAR_PLACEHOLDER = String.fromCharCode(ESCAPE_BASE + 0x24);
export function protectDollarEscapes(text: string): string {
  if (!text.includes('\\$')) return text;
  const kept = dataRanges(text);
  return text.replace(DOLLAR_ESCAPE_RE, (match: string, offset: number) =>
    kept.some(([s, e]) => offset >= s && offset < e) ? match : DOLLAR_PLACEHOLDER);
}

/** Remove the link marks from parsed spans, recording each link as a
 *  range of the spans it covers (`InlineSpan.links`); a span left empty
 *  (it held marks only) is dropped. `hrefs` are the targets in order. */
function takeLinkMarks(spans: InlineSpan[], hrefs: readonly string[], markStyles: readonly string[] = [], glosses: readonly (GlossaryUseMark | undefined)[] = []): InlineSpan[] {
  const out: InlineSpan[] = [];
  let next = 0;
  let open: string | undefined;
  // What the words of the open link are, when it is a glossary use's (#1988).
  let gloss: GlossaryUseMark | undefined;
  // The highlight mark open (#888): its style and number.
  let nextMark = 0;
  let mark: { style: string; id: number } | undefined;
  // How deep the struck-through runs (`~~…~~`) open here are nested, and
  // the outermost one's number.
  let strike = 0;
  let nextStrike = 0;
  let strikeId = 0;
  // The same for the underlined runs (`:underline[…]`, `++…++`).
  let under = 0;
  let nextUnder = 0;
  let underId = 0;
  for (const span of spans) {
    let text = '';
    let start = 0;
    let markStart = 0;
    let strikeStart = 0;
    let underStart = 0;
    const links: InlineLink[] = [];
    const close = () => {
      if (open !== undefined && text.length > start) links.push({ start, end: text.length, href: open, ...(gloss ? { gloss } : {}) });
    };
    const closeMark = () => {
      if (mark && text.length > markStart) links.push({ start: markStart, end: text.length, href: '', mark });
    };
    const closeStrike = () => {
      if (strike > 0 && text.length > strikeStart) links.push({ start: strikeStart, end: text.length, href: '', strike: { id: strikeId } });
    };
    const closeUnder = () => {
      if (under > 0 && text.length > underStart) links.push({ start: underStart, end: text.length, href: '', underline: { id: underId } });
    };
    for (let i = 0; i < span.text.length; i++) {
      const ch = span.text[i]!;
      if (ch === LINK_OPEN) {
        gloss = glosses[next];
        open = hrefs[next++];
        start = text.length;
      } else if (ch === LINK_CLOSE) {
        close();
        open = undefined;
        gloss = undefined;
      } else if (ch === MARK_OPEN) {
        mark = { style: markStyles[nextMark] ?? '', id: nextMark };
        nextMark++;
        markStart = text.length;
      } else if (ch === MARK_CLOSE) {
        closeMark();
        mark = undefined;
      } else if (ch === STRIKE_OPEN) {
        // A run inside another adds nothing: the text is struck once.
        if (strike === 0) {
          strikeStart = text.length;
          strikeId = nextStrike++;
        }
        strike++;
      } else if (ch === STRIKE_CLOSE) {
        if (strike === 1) closeStrike();
        strike = Math.max(0, strike - 1);
      } else if (ch === UNDERLINE_OPEN) {
        if (under === 0) {
          underStart = text.length;
          underId = nextUnder++;
        }
        under++;
      } else if (ch === UNDERLINE_CLOSE) {
        if (under === 1) closeUnder();
        under = Math.max(0, under - 1);
      } else {
        text += ch;
      }
    }
    // A link, a mark or a struck-through or underlined run still open runs
    // on into the next span.
    close();
    closeMark();
    closeStrike();
    closeUnder();
    if (text.length === 0) continue;
    out.push(links.length > 0 ? { ...span, text, links } : text === span.text ? span : { ...span, text });
  }
  return out;
}

/**
 * Split a text region into italic/non-italic spans, carrying an ambient bold flag.
 */
function splitItalicSpans(text: string, bold: boolean, forcedItalic: boolean, out: InlineSpan[]): void {
  if (forcedItalic) {
    if (text.length > 0) splitScriptSpans(text, bold, true, out);
    return;
  }
  if (!text.includes('*') && !text.includes('_')) {
    if (text.length > 0) splitScriptSpans(text, bold, false, out);
    return;
  }
  ITALIC_RE.lastIndex = 0;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = ITALIC_RE.exec(text)) !== null) {
    if (m.index > last) {
      const before = text.slice(last, m.index);
      if (before.length > 0) splitScriptSpans(before, bold, false, out);
    }
    const inner = m[1] ?? m[2]!;
    if (inner.length > 0) splitScriptSpans(inner, bold, true, out);
    last = m.index + m[0].length;
  }
  if (last < text.length) {
    const rest = text.slice(last);
    if (rest.length > 0) splitScriptSpans(rest, bold, false, out);
  }
}

/**
 * Parse inline formatting to produce spans with bold and italic flags.
 * Recognizes ***bold italic***, **bold**, *italic* (and underscore equivalents),
 * `^sup^` / `~sub~`, `~~strikethrough~~`, `:underline[…]` and `:smallcaps[…]`;
 * `++underline++` too with `options.plusUnderline` (`bodyText.plusUnderline`,
 * #1465).
 */
export function parseInlineFormatting(text: string, options?: InlineFormatOptions): InlineSpan[] {
  if (!hasInlineMarkupChars(text, options?.plusUnderline === true)) {
    return text.length === 0 ? [] : [{ text, bold: false, italic: false }];
  }
  // Links keep their text between two marks while the emphasis scanners
  // run — so a link inside, across or around emphasis never changes how
  // the text splits into spans — and become ranges once the spans exist.
  const hrefs: string[] = [];
  // What the words of a glossary use's link are (#1988), by link.
  const glosses: (GlossaryUseMark | undefined)[] = [];
  // Highlight marks (`:mark[…]{style}`, #888) keep their text between two
  // marks too, their styles queued, and become ranges the same way.
  const markStyles: string[] = [];
  // Chinese annotations (`:dots[…]`, `:ruby[…]{rt="…"}`, `{紅樓|hóng|lóu}`…)
  // become marks around their text, their attributes queued, before the
  // emphasis scanners run (#193, #194, #195); so do the orientation marks
  // of vertical text (`:tcy[…]`, `:upright[…]`, `:sideways[…]`, #190),
  // which may sit inside an annotation.
  const annotations: QueuedAnnotation[] = [];
  // Underlined text (`:underline[…]`, and `++…++` when it is on) keeps its
  // text between two marks too, and becomes a range the same way.
  let struck = false;
  const underline = (inner: string): string => {
    struck = true;
    return UNDERLINE_OPEN + inner + UNDERLINE_CLOSE;
  };
  const highlighted = replaceMarkSyntax(markUnderlineDirective(protectEscapes(readEscapes(text)), underline), (inner, style) => {
    markStyles.push(style);
    return MARK_OPEN + inner + MARK_CLOSE;
  });
  // Struck-through text (`~~…~~`) likewise; read before the single-tilde
  // subscripts, once link destinations are out of the text.
  const strikes = markStrikethrough(stripNonEmphasisFormatting(markAnnotations(markOrientation(markSmallCaps(highlighted)), annotations, restoreEscapes), hrefs, glosses), (inner) => {
    struck = true;
    return STRIKE_OPEN + inner + STRIKE_CLOSE;
  });
  const cleaned = options?.plusUnderline ? markUnderline(strikes, underline) : strikes;
  const spans: InlineSpan[] = [];

  if (!cleaned.includes('*') && !cleaned.includes('_')) {
    if (cleaned.length > 0) splitScriptSpans(cleaned, false, false, spans);
  } else {
    BOLD_RE.lastIndex = 0;
    let lastIndex = 0;
    let match: RegExpExecArray | null;

    while ((match = BOLD_RE.exec(cleaned)) !== null) {
      if (match.index > lastIndex) {
        splitItalicSpans(cleaned.slice(lastIndex, match.index), false, false, spans);
      }
      const triple = match[1] ?? match[2];
      if (triple !== undefined) {
        splitItalicSpans(triple, true, true, spans);
      } else {
        const inner = match[3] ?? match[4]!;
        splitItalicSpans(inner, true, false, spans);
      }
      lastIndex = match.index + match[0].length;
    }

    if (lastIndex < cleaned.length) {
      splitItalicSpans(cleaned.slice(lastIndex), false, false, spans);
    }
  }

  if (spans.length === 0) {
    const trimmed = cleaned.trim();
    if (trimmed.length > 0) {
      splitItalicSpans(trimmed, false, false, spans);
    }
  }

  for (const s of spans) if (ESCAPED_RE.test(s.text)) s.text = restoreEscapes(s.text);
  // Small caps first: its marks split spans without moving link ranges,
  // which are taken from the finished spans.
  const marked = applyAnnotationMarks(applyOrientationMarks(applySmallCapsMarks(dropMarkupBoundaries(spans))), annotations);
  return hrefs.length > 0 || markStyles.length > 0 || struck ? takeLinkMarks(marked, hrefs, markStyles, glosses) : marked;
}
