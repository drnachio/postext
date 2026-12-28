/**
 * Footnotes (`[^id]` markers, `[^id]: text` definitions): the definitions
 * leave the flow, the markers are numbered in citation order, and each note
 * is set as a paragraph in the footnote style — at the foot of the column
 * that cites it (`footnotes.placement: 'column'`, placed by `build.ts`) or
 * after the chapter's last block (`'chapterEnd'`, see
 * {@link appendChapterEndNotes}).
 */

import type { ContentBlock, InlineSpan } from '../../parse/index.js';
import type { DigitSystem, Dimension, FootnoteNumberFormat, FootnoteNumbering as FootnoteNumberingMode, ResolvedParagraphStyleConfig } from '../../types.js';
import { documentNumeralStyle, formatNumeral } from '../../numerals/numbering.js';
import type { ResolvedConfig, VDTLine } from '../../vdt.js';
import { hasCJK } from '../../measure/cjk/cjk.js';

/** Id of the paragraph style the notes are set in (not a user style). */
export const FOOTNOTE_STYLE_ID = '__postext-footnote';

/** Container id of the synthetic `:::paragraphs` blocks that hold the
 *  notes of a chapter (`chapterEnd`): far past any id the parser hands out. */
const CHAPTER_END_CONTAINER_BASE = 1_000_000_000;

/** The definitions of a document and the blocks left once they are out of
 *  the flow. The first definition of an id wins. */
export function splitFootnoteDefinitions(blocks: readonly ContentBlock[]): {
  blocks: ContentBlock[];
  defs: Map<string, ContentBlock>;
} {
  const defs = new Map<string, ContentBlock>();
  if (!blocks.some((b) => b.footnoteDef !== undefined)) return { blocks: blocks as ContentBlock[], defs };
  const out: ContentBlock[] = [];
  for (const b of blocks) {
    if (b.footnoteDef === undefined) { out.push(b); continue; }
    if (!defs.has(b.footnoteDef)) defs.set(b.footnoteDef, b);
  }
  return { blocks: out, defs };
}

/** Whether the document cites any footnote. */
export function citesFootnotes(blocks: readonly ContentBlock[]): boolean {
  return blocks.some((b) => b.spans.some((s) => s.footnote));
}

/** A heading that opens a chapter: numbering starts again under it. */
function opensChapter(b: ContentBlock): boolean {
  return b.type === 'heading' && b.level === 1;
}

export interface FootnoteNumbering {
  /** Note id → printed number. */
  numbers: Map<string, string>;
  /** Note id → its count (what `numbers` writes). */
  counts: Map<string, number>;
  /** Chapters of the document in order: the ids first cited in each, in
   *  citation order, and the index of the block that closes it (the last
   *  block before the next chapter's heading, or the last block). */
  chapters: { ids: string[]; lastBlock: number }[];
}

/** The reference symbols of `numberFormat: 'symbols'` (#538), in the
 *  order the notes of a page take them. */
export const DEFAULT_FOOTNOTE_SYMBOLS: readonly string[] = Object.freeze(['*', '†', '‡', '§', '‖', '¶']);

/** What a note's count is written in: a numeral style, or reference
 *  symbols (`numberFormat: 'symbols'`): the default sequence, or the one
 *  given. */
export type FootnoteFormat = FootnoteNumberFormat | { symbols: readonly string[] };

/** The `n`th reference symbol of `symbols`: the sequence, then each symbol
 *  doubled (`**`, `††`…), tripled… */
export function footnoteSymbol(n: number, symbols: readonly string[] = DEFAULT_FOOTNOTE_SYMBOLS): string {
  const seq = symbols.length > 0 ? symbols : DEFAULT_FOOTNOTE_SYMBOLS;
  if (!Number.isInteger(n) || n < 1) return '';
  return seq[(n - 1) % seq.length]!.repeat(Math.floor((n - 1) / seq.length) + 1);
}

/** The format the notes of a document are written in: a decimal number
 *  in the document's digits (`numerals`), the named numeral style, or the
 *  symbol sequence. */
export function footnoteFormatOf(
  f: { numberFormat: FootnoteNumberFormat; symbols?: readonly string[] },
  digits?: DigitSystem,
): FootnoteFormat {
  if (f.numberFormat === 'symbols') return { symbols: f.symbols ?? DEFAULT_FOOTNOTE_SYMBOLS };
  return documentNumeralStyle(f.numberFormat, digits);
}

/** A note's count as printed in `format`, inside `template`
 *  (`footnotes.markerTemplate`, `{n}` standing for the number). Formats
 *  with no symbol for a count (`circled-decimal` past 50 does write
 *  decimal) fall back to it. */
export function formatFootnoteNumber(n: number, format: FootnoteFormat = 'decimal', template?: string): string {
  const number = (format === 'symbols' ? footnoteSymbol(n)
    : typeof format === 'string' ? formatNumeral(n, format)
      : footnoteSymbol(n, format.symbols)) || String(n);
  return template ? template.split('{n}').join(number) : number;
}

/** Where a note's own number stands: `footnotes.noteNumberPosition`, else
 *  as the marker in the text — on the line at the note's size for a side
 *  marker, and for a right one in vertical text (a superscript in
 *  horizontal text, as the marker is there). */
export function noteNumberPositionOf(
  f: { markerPosition: 'superscript' | 'inline' | 'side' | 'right'; noteNumberPosition?: 'superscript' | 'inline' },
  vertical = false,
): 'superscript' | 'inline' {
  if (f.noteNumberPosition) return f.noteNumberPosition;
  if (f.markerPosition === 'side') return 'inline';
  if (f.markerPosition === 'right') return vertical ? 'inline' : 'superscript';
  return f.markerPosition;
}

/** Number the notes in order of first citation, starting again at each
 *  chapter (`numbering: 'chapter'`) or running on through the document.
 *  `startAt` is the last number an earlier document of the book used
 *  (`'document'` numbering). `'page'` and `'column'` start from the
 *  chapter's count: the layout numbers them again where they land (see
 *  {@link numberFootnotesByPlacement}). */
export function numberFootnotes(
  blocks: readonly ContentBlock[],
  numbering: FootnoteNumberingMode,
  startAt = 0,
  format: FootnoteFormat = 'decimal',
  template?: string,
): FootnoteNumbering {
  const numbers = new Map<string, string>();
  const counts = new Map<string, number>();
  const chapters: { ids: string[]; lastBlock: number }[] = [{ ids: [], lastBlock: blocks.length - 1 }];
  let n = numbering === 'document' ? startAt : 0;
  const visit = (spans: readonly InlineSpan[]): void => {
    for (const s of spans) {
      if (s.footnote && !numbers.has(s.footnote.id)) {
        counts.set(s.footnote.id, ++n);
        numbers.set(s.footnote.id, formatFootnoteNumber(n, format, template));
        chapters[chapters.length - 1]!.ids.push(s.footnote.id);
      }
      if (s.chip) visit(s.chip.spans);
    }
  };
  for (let i = 0; i < blocks.length; i++) {
    const b = blocks[i]!;
    if (opensChapter(b) && i > 0) {
      chapters[chapters.length - 1]!.lastBlock = i - 1;
      chapters.push({ ids: [], lastBlock: blocks.length - 1 });
      if (numbering !== 'document') n = 0;
    }
    visit(b.spans);
  }
  return { numbers, counts, chapters };
}

/**
 * `'page'` / `'column'` / `'spread'` numbering: the notes counted again
 * from 1 on every page (in every column, on every spread), in the order the
 * layout set them — the columns of a page in reading order, the notes of a
 * column top to bottom. `areas` are each page's footnote areas
 * (`VDTPage.footnoteAreas`). A spread is the even book page and the odd
 * one after it (`index + pageIndexOffset + 1` is a page's number); its
 * notes stand on both pages (sidenotes that overflow, JLReq §4.2.6), so
 * they are counted in citation order (`order`: a note's rank, by its
 * first marker). Notes the layout set nowhere keep no number (the caller
 * keeps theirs).
 */
export function numberFootnotesByPlacement(
  pages: readonly { index?: number; footnoteAreas?: readonly { columnIndex: number; noteIds: readonly string[] }[] }[],
  numbering: 'page' | 'column' | 'spread',
  format: FootnoteFormat = 'decimal',
  template?: string,
  pageIndexOffset = 0,
  order?: ReadonlyMap<string, number>,
): { numbers: Map<string, string>; counts: Map<string, number> } {
  const numbers = new Map<string, string>();
  const counts = new Map<string, number>();
  const assign = (ids: readonly string[]): void => {
    let n = 0;
    for (const id of ids) {
      if (counts.has(id)) continue;
      counts.set(id, ++n);
      numbers.set(id, formatFootnoteNumber(n, format, template));
    }
  };
  if (numbering === 'spread') {
    const spreads = new Map<number, string[]>();
    pages.forEach((page, i) => {
      const spread = Math.floor(((page.index ?? i) + pageIndexOffset + 1) / 2);
      let ids = spreads.get(spread);
      if (!ids) spreads.set(spread, (ids = []));
      const areas = [...(page.footnoteAreas ?? [])].sort((a, b) => a.columnIndex - b.columnIndex);
      for (const area of areas) for (const id of area.noteIds) if (!ids.includes(id)) ids.push(id);
    });
    const rank = (id: string): number => order?.get(id) ?? Number.MAX_SAFE_INTEGER;
    for (const ids of spreads.values()) assign(order ? [...ids].sort((a, b) => rank(a) - rank(b)) : ids);
    return { numbers, counts };
  }
  for (const page of pages) {
    const areas = [...(page.footnoteAreas ?? [])].sort((a, b) => a.columnIndex - b.columnIndex);
    let n = 0;
    let column: number | undefined;
    for (const area of areas) {
      if (numbering === 'column' && area.columnIndex !== column) n = 0;
      column = area.columnIndex;
      for (const id of area.noteIds) {
        if (counts.has(id)) continue;
        counts.set(id, ++n);
        numbers.set(id, formatFootnoteNumber(n, format, template));
      }
    }
  }
  return { numbers, counts };
}

/** Whether two numberings print the same number for every note. */
export function sameFootnoteNumbers(a: ReadonlyMap<string, string>, b: ReadonlyMap<string, string>): boolean {
  if (a.size !== b.size) return false;
  for (const [id, v] of a) if (b.get(id) !== v) return false;
  return true;
}

/** Numbers a whole markdown body's notes end on — the `startAt` of the
 *  next document under `'document'` numbering. */
export function lastFootnoteNumber(numbering: FootnoteNumbering): number {
  let max = 0;
  for (const v of numbering.counts.values()) max = Math.max(max, v);
  return max;
}

/** The paragraph style the notes are set in, from `footnotes`: the body
 *  face at the note size and leading. */
export function footnoteParagraphStyle(resolved: ResolvedConfig): ResolvedParagraphStyleConfig {
  const f = resolved.footnotes;
  const body = resolved.bodyText;
  /** A length in body `em` as a length in the body size's unit. */
  const inBody = (d: Dimension): Dimension => (d.unit === 'em' || d.unit === 'rem'
    ? { value: d.value * body.fontSize.value, unit: body.fontSize.unit }
    : d);
  const fontSize = inBody(f.fontSize);
  // After the chapter the notes stand off the text by the separator's
  // spaces (there is no rule there).
  const above = inBody(f.spaceAbove);
  const belowRule = inBody(f.spaceBelowRule);
  const marginTop = above.unit === belowRule.unit
    ? { value: above.value + belowRule.value, unit: above.unit }
    : above;
  return {
    id: FOOTNOTE_STYLE_ID,
    name: FOOTNOTE_STYLE_ID,
    fontFamily: body.fontFamily,
    fontSize,
    lineHeight: f.lineHeight,
    color: f.color ?? body.color,
    textAlign: f.textAlign ?? body.textAlign,
    ...(body.boldColor ? { boldColor: body.boldColor } : {}),
    ...(body.italicColor ? { italicColor: body.italicColor } : {}),
    fontWeight: body.fontWeight,
    boldFontWeight: body.boldFontWeight,
    italic: false,
    smallCaps: false,
    hyphenation: body.hyphenation.enabled,
    indent: { value: 0, unit: 'em' },
    firstLineIndent: f.firstLineIndent,
    hangingIndent: f.hangingIndent,
    spaceBetween: f.spaceBetween,
    marginTop,
    marginBottom: { value: 0, unit: 'em' },
    snapToGrid: true,
    textTransform: 'none',
    // The notes' own rule between CJK characters (#705); unset, the
    // document's, as for any paragraph style.
    ...(f.wordBreak ? { wordBreak: f.wordBreak } : {}),
  };
}

/** The resolved config with the footnote style among its paragraph styles
 *  (for the `chapterEnd` containers). */
export function withFootnoteStyle(resolved: ResolvedConfig): ResolvedConfig {
  if (resolved.paragraphStyles.some((s) => s.id === FOOTNOTE_STYLE_ID)) return resolved;
  return { ...resolved, paragraphStyles: [...resolved.paragraphStyles, footnoteParagraphStyle(resolved)] };
}

/** Separator between a note's number and its text: an en space, set as a
 *  fixed space (`InlineSpan.fixedSpace`) so that justification neither
 *  stretches nor shrinks it and the line never breaks there: the gap is as
 *  wide in a justified note as in a ragged one-line note. */
const NUMBER_GAP = '\u2002';
/** `footnotes.numberGap: 'em'`: a full em, the ideographic space in CJK
 *  text (one cell down a vertical line) and an em space in other text. */
const NUMBER_GAP_CJK_EM = '\u3000';
const NUMBER_GAP_EM = '\u2003';

/** The paragraph a note is set as: its number (a superscript, or at the
 *  note's size with `markerPosition: 'inline'`) and its text. The number
 *  maps back to the definition's start. `gap`: `footnotes.numberGap`. */
export function noteContentBlock(
  def: ContentBlock | undefined,
  id: string,
  number: string,
  markerPosition: 'superscript' | 'inline' = 'superscript',
  gap: 'en' | 'em' = 'en',
): ContentBlock {
  void id;
  const text = def?.text ?? '';
  const spans = def?.spans ?? [];
  const sourceStart = def?.sourceStart ?? 0;
  const space = gap === 'em' ? (hasCJK(number + text) ? NUMBER_GAP_CJK_EM : NUMBER_GAP_EM) : NUMBER_GAP;
  const prefix = `${number}${space}`;
  return {
    type: 'paragraph',
    text: prefix + text,
    spans: [
      { text: number, bold: false, italic: false, ...(markerPosition === 'superscript' ? { script: 'sup' as const } : {}) },
      { text: space, bold: false, italic: false, fixedSpace: true },
      ...spans,
    ],
    sourceStart,
    sourceEnd: def?.sourceEnd ?? sourceStart,
    sourceMap: [...new Array<number>(prefix.length).fill(sourceStart), ...(def?.sourceMap ?? [])],
    // A note written in a block of its own direction (`[^id]: …` inside
    // `:::paragraphs{dir=rtl}`) is set in it (#371).
    ...(def?.direction ? { direction: def.direction } : {}),
    // A link note's QR code (#1302) goes with it.
    ...(def?.linkQr !== undefined ? { linkQr: def.linkQr } : {}),
    // The spaces typed in it in the editing layout (#1860) have their place.
    ...(def?.editing ? { editing: true as const } : {}),
  };
}

/** `'chapterEnd'`: the notes of each chapter, in citation order, as a
 *  `:::paragraphs` container in the footnote style after the chapter's last
 *  block. Returns the blocks unchanged when nothing is cited. */
export function appendChapterEndNotes(
  blocks: readonly ContentBlock[],
  numbering: FootnoteNumbering,
  defs: ReadonlyMap<string, ContentBlock>,
  markerPosition: 'superscript' | 'inline' = 'superscript',
  gap: 'en' | 'em' = 'en',
): ContentBlock[] {
  if (numbering.numbers.size === 0) return blocks as ContentBlock[];
  const out: ContentBlock[] = [];
  let chapter = 0;
  const flush = (upTo: number): void => {
    while (chapter < numbering.chapters.length && numbering.chapters[chapter]!.lastBlock <= upTo) {
      const { ids } = numbering.chapters[chapter]!;
      if (ids.length > 0) {
        const id = CHAPTER_END_CONTAINER_BASE + chapter;
        const at = out[out.length - 1]?.sourceEnd ?? 0;
        const marker = (type: 'containerStart' | 'containerEnd'): ContentBlock => ({
          type,
          text: '',
          spans: [],
          containerName: 'paragraphs',
          ...(type === 'containerStart' ? { containerAttrs: { style: FOOTNOTE_STYLE_ID } } : {}),
          containerId: id,
          sourceStart: at,
          sourceEnd: at,
          sourceMap: [],
        });
        out.push(marker('containerStart'));
        for (const noteId of ids) {
          out.push({ ...noteContentBlock(defs.get(noteId), noteId, numbering.numbers.get(noteId)!, markerPosition, gap), footnoteNote: noteId });
        }
        out.push(marker('containerEnd'));
      }
      chapter++;
    }
  };
  for (let i = 0; i < blocks.length; i++) {
    out.push(blocks[i]!);
    flush(i);
  }
  flush(Infinity);
  return out;
}

/** The blocks in the order in which the pages print them: with
 *  `'chapterEnd'`, the notes that the text calls stand after their chapter.
 *  What they name is numbered there. Other definitions stay where they are,
 *  and number nothing. */
export function notesAsPrinted(blocks: readonly ContentBlock[], placement: string): ContentBlock[] {
  if (placement !== 'chapterEnd' || !blocks.some((b) => b.footnoteDef !== undefined)) return blocks as ContentBlock[];
  const { blocks: text, defs } = splitFootnoteDefinitions(blocks);
  const numbering = numberFootnotes(text, 'chapter');
  return appendChapterEndNotes(text, numbering, defs).map((b) => {
    const def = b.footnoteNote !== undefined ? defs.get(b.footnoteNote) : undefined;
    return def ? { ...def, ...b, footnoteDef: undefined } : b;
  });
}

/** The notes the lines cite, in order (each id once). */
export function footnoteIdsOfLines(lines: readonly VDTLine[]): string[] {
  const ids: string[] = [];
  for (const line of lines) {
    for (const seg of line.segments ?? []) {
      if (seg.footnoteId !== undefined && !ids.includes(seg.footnoteId)) ids.push(seg.footnoteId);
    }
  }
  return ids;
}
