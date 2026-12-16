/**
 * Verse line by line (#620): a `:::verse` poem whose lines carry no
 * hemistich separator (or `layout="lines"` on its fence), set as it is
 * written. Every source line is a line of verse, a run of blank lines a
 * stanza break, leading whitespace an indent.
 *
 * - Each stanza is a paragraph block of its own (`VerseInfo.stanza`), so a
 *   column or page breaks between stanzas by the paragraph rules, and
 *   inside one by the orphan and widow rules, which then count the
 *   stanza's lines. The space between stanzas is the block's bottom
 *   margin (`stanzaSpace`, one line of the poem's leading by default).
 * - A line's indent is its leading spaces × `indentStep` (a tab counts
 *   four spaces, an ideographic space two). A stepped line (`+ …`) starts
 *   where the line above ended, a word space on.
 * - A line a little wider than the measure tightens its word spaces, down
 *   to `bodyText.minWordSpacing` of their natural width (the shrink limit
 *   of justified text), and stays on one line (`tighten`, default on); the
 *   segments carry the tighter spaces, so every renderer paints them.
 * - A line still wider than the measure turns over: `turnover="hang"` sets the
 *   rest on the line after it, `hang` (the style's `hangingIndent`, else
 *   `bodyText.verse.hang`) in from the line's own start; `turnover="right"`
 *   sets it flush with the end side behind an opening bracket
 *   (`turnoverMark`). Turnovers break at word spaces (and hyphenate only
 *   when the poem's style asks for hyphenation itself).
 * - `align="center"` (the default in horizontal text) centres the poem as a
 *   block on its longest line, every line flush with the block's start;
 *   `align="start"` (the default in vertical text, where the poem hangs
 *   from the head) sets it flush with the measure's start.
 *
 * - An empty line (`\` alone, #1868) is a line of the stanza with no
 *   text: one segment without text or width (as the editing layout's
 *   empty lines, `pipeline/blocks/editingLines.ts`), where its indent or
 *   its step puts its start. It takes no number.
 *
 * The lines carry final segment widths and their own `bbox.x` (the block is
 * set flush left), in the flow frame, as the bayt layout's do
 * (`pipeline/text/verse.ts`): every renderer paints them as measured. A poem
 * whose direction opposes its frame's (a Latin poem in an Arabic book) is
 * measured from its own start side.
 */

import type { ContentBlock, InlineSpan } from '../../parse/index.js';
import type { DirectiveAttrs } from '../../parse/types.js';
import type { ResolvedConfig, VDTLine, VDTLineSegment } from '../../vdt.js';
import { createBoundingBox } from '../../vdt.js';
import type { MeasuredBlock, MeasurementCache, MeasureBlockOptions } from '../../measure/index.js';
import { measureRichBlock } from '../../measure/index.js';
import { cachedMeasureRichBlock, memoizeMeasureOptions } from '../../measure/cache.js';
import { pickSpanFont, textWidth } from '../../measure/rich.js';
import { measureLanguageKey, measurementGeneration, normalSpaceWidthFor } from '../../measure/canvas.js';
import { lineBaselineOffset } from '../../measure/vertical.js';
import { sliceSpan } from '../../parse/links.js';
import { dimensionToPx } from '../../units.js';
import type { ResolvedVerseConfig } from '../../types.js';
import type { BlockStyle } from '../styles.js';
import { lengthAttr } from './verse.js';
import { stampHangingSpaces } from '../blocks/editingLines.js';

/** Measure a line of verse on one line. */
const ONE_LINE = 1e7;

/** A poem's line-layout settings, read from its fence over
 *  `bodyText.verse`. */
export interface VerseLinesSettings {
  /** Width of one leading space, px. */
  indentStepPx: number;
  turnover: 'hang' | 'right';
  /** Indent of a hanging turnover from its line's start, px. */
  hangPx: number;
  turnoverMark: string;
  /** Space between two stanzas, px. */
  stanzaSpacePx: number;
  /** Stanzas of this many lines or fewer stay whole; 0: off. */
  keepStanzas: number;
  align: 'center' | 'start';
  /** Whether a line too wide for the measure tightens its word spaces
   *  (down to `bodyText.minWordSpacing`) before it turns over. */
  tighten: boolean;
}

/** Whether a stanza block is set line by line: a stanza of the line layout,
 *  unless the fence named no layout and the configuration was stored
 *  before #620 (`bodyText.verse.layout: 'bayt'`), when it is set as single
 *  hemistichs, as postext 1.22 set a poem with no separator. */
export function versesLineByLine(raw: ContentBlock, resolved: ResolvedConfig): boolean {
  const stanza = raw.verse?.stanza;
  return stanza !== undefined && !(stanza.auto && resolved.bodyText.verse.layout === 'bayt');
}

/** `tighten=false` / `tighten=true` on a fence; undefined when absent or
 *  neither. */
function switchAttr(value: string | undefined): boolean | undefined {
  const v = value?.trim().toLowerCase();
  return v === 'true' || v === '' ? true : v === 'false' ? false : undefined;
}

/** A whole number of lines or none (`keepStanzas=5`). */
function countAttr(value: string | undefined): number | undefined {
  const m = /^\s*(\d+)\s*$/.exec(value ?? '');
  return m ? Number(m[1]) : undefined;
}

/** The space between stanzas a fence asks for: a bare number counts lines
 *  of the poem's leading (`stanzaSpace=0.5`), a length is that length
 *  (`stanzaSpace=6pt`). */
function stanzaSpaceAttr(value: string | undefined, lineHeightPx: number, dpi: number, fontSizePx: number): number | undefined {
  const v = value?.trim();
  if (!v) return undefined;
  if (/^(\d+(?:\.\d+)?|\.\d+)$/.test(v)) return Number(v) * lineHeightPx;
  return lengthAttr(v, dpi, fontSizePx);
}

/** The hanging indent of the paragraph style a poem's fence names, px;
 *  undefined when it names none, or one that sets none. */
function styleHangPx(attrs: DirectiveAttrs, resolved: ResolvedConfig, fontSizePx: number): number | undefined {
  const id = attrs.style?.trim();
  if (!id) return undefined;
  const cfg = resolved.paragraphStyles.find((s) => s.id === id);
  if (!cfg) return undefined;
  const px = dimensionToPx(cfg.hangingIndent, resolved.page.dpi, fontSizePx);
  return px > 0 ? px : undefined;
}

/** A poem's settings (see {@link VerseLinesSettings}). */
export function verseLinesSettings(
  attrs: DirectiveAttrs,
  style: Pick<BlockStyle, 'fontSizePx' | 'lineHeightPx'>,
  resolved: ResolvedConfig,
  vertical: boolean,
): VerseLinesSettings {
  const cfg: ResolvedVerseConfig = resolved.bodyText.verse;
  const dpi = resolved.page.dpi;
  const em = style.fontSizePx;
  const turnover = attrs.turnover?.trim();
  const align = attrs.align?.trim();
  return {
    indentStepPx: Math.max(0, lengthAttr(attrs.indentStep, dpi, em) ?? dimensionToPx(cfg.indentStep, dpi, em)),
    turnover: turnover === 'right' || turnover === 'hang' ? turnover : cfg.turnover,
    hangPx: Math.max(0, lengthAttr(attrs.hang, dpi, em) ?? styleHangPx(attrs, resolved, em) ?? dimensionToPx(cfg.hang, dpi, em)),
    turnoverMark: attrs.turnoverMark ?? cfg.turnoverMark,
    stanzaSpacePx: Math.max(0, stanzaSpaceAttr(attrs.stanzaSpace, style.lineHeightPx, dpi, em) ?? cfg.stanzaSpace * style.lineHeightPx),
    keepStanzas: countAttr(attrs.keepStanzas) ?? cfg.keepStanzas,
    align: align === 'start' || align === 'center' ? align : vertical ? 'start' : 'center',
    tighten: switchAttr(attrs.tighten) ?? cfg.tighten,
  };
}

/** A stanza's lines of verse: its spans cut at the line feeds. */
export function stanzaRows(spans: readonly InlineSpan[]): InlineSpan[][] {
  const rows: InlineSpan[][] = [[]];
  for (const span of spans) {
    let from = 0;
    for (let i = 0; i <= span.text.length; i++) {
      if (i < span.text.length && span.text[i] !== '\n') continue;
      if (i > from) rows[rows.length - 1]!.push(sliceSpan(span, from, i));
      if (i < span.text.length) rows.push([]);
      from = i + 1;
    }
  }
  return rows;
}

export interface VerseLinesInput {
  /** The stanza, its spans resolved for measuring. */
  contentBlock: ContentBlock;
  /** Every stanza of the poem in order, spans resolved likewise; the
   *  stanza being set among them (at `contentBlock.verse.stanza.index`). */
  poem: readonly ContentBlock[];
  style: BlockStyle;
  /** The measure, px. */
  measureMaxWidth: number;
  settings: VerseLinesSettings;
  /** The poem's direction and its frame's. */
  direction: 'ltr' | 'rtl';
  frameDirection: 'ltr' | 'rtl';
  /** `bodyText.minWordSpacing`: how far a word space may tighten, as a
   *  share of its natural width. */
  minWordSpacing: number;
  /** How a line that turns over is broken while a line-edge rule is
   *  avoided (`lineEdgeBreaking`, #1542): its turnovers weighed whole. */
  rules?: MeasureBlockOptions;
  cache?: MeasurementCache;
}

/** A line's word spaces tightened, down to `minWordSpacing` of their
 *  natural width each and in proportion to what each can give, so the
 *  line comes to `excess` px narrower; undefined when they cannot give
 *  that much. Fixed spaces (a `keepSpaces` caesura) are text and never
 *  tighten, nor does a CJK autospace. The segments are copies: the
 *  measured line stays as the cache holds it. */
export function tightenedSegments(segments: readonly VDTLineSegment[], excess: number, minWordSpacing: number): { segments: VDTLineSegment[]; ratio: number } | undefined {
  const floor = Math.max(0, Math.min(1, minWordSpacing));
  const give = (seg: VDTLineSegment): number => (seg.kind === 'space' && !seg.autospace && !seg.labelTab ? Math.max(0, seg.width * (1 - floor)) : 0);
  let natural = 0;
  let shrinkable = 0;
  for (const seg of segments) {
    const g = give(seg);
    if (g > 0) {
      natural += seg.width;
      shrinkable += g;
    }
  }
  if (excess <= 0 || shrinkable <= 0 || excess > shrinkable + 1e-6) return undefined;
  const share = Math.min(1, excess / shrinkable);
  const out = segments.map((seg) => {
    const g = give(seg);
    return g > 0 ? { ...seg, width: seg.width - g * share } : seg;
  });
  return { segments: out, ratio: (natural - shrinkable * share) / natural };
}

/** Poem-level memo (#2244): a multi-stanza `:::verse` poem is asked for
 *  each stanza separately against all of its stanzas (to centre on the
 *  longest line and step lines across stanzas). Laying out every stanza of
 *  the poem once and keying on the first stanza's `verse` metadata (shared
 *  across all stanzas of the poem) turns O(stanzas²) into O(stanzas). */
const poemLinesMemo = new WeakMap<object, { key: string; byStanza: Map<number, MeasuredBlock> }>();

function verseLinesKey(input: VerseLinesInput): string {
  const { style } = input;
  const poemData = input.poem.map((b) => [b.spans, b.verse?.stanza ?? null]);
  return JSON.stringify([
    poemData,
    style.fontString, style.boldFontString ?? null, style.italicFontString ?? null, style.boldItalicFontString ?? null,
    style.lineHeightPx, style.hyphenate, style.hyphenationZonePx ?? null,
    input.measureMaxWidth, input.settings, input.direction, input.frameDirection,
    input.minWordSpacing, input.rules ?? null,
    measureLanguageKey(), measurementGeneration(),
  ]);
}

function copyMeasured<T>(value: T): T {
  if (Array.isArray(value)) return value.map(copyMeasured) as T;
  if (typeof value !== 'object' || value === null) return value;
  const out: Record<string, unknown> = {};
  for (const key in value) out[key] = copyMeasured((value as Record<string, unknown>)[key]);
  return out as T;
}

/** Lay a stanza out (see the module comment). */
export function measureVerseLines(input: VerseLinesInput): MeasuredBlock {
  const stanza = input.contentBlock.verse?.stanza;
  if (!stanza) return { lines: [], totalHeight: 0 };
  const first = input.poem[0];
  const anchor: object | undefined = first ? (first.verse ?? first) : undefined;
  if (anchor) {
    const key = verseLinesKey(input);
    let held = poemLinesMemo.get(anchor);
    if (held?.key !== key) {
      held = { key, byStanza: layOutPoemLines(input) };
      poemLinesMemo.set(anchor, held);
    }
    const found = held.byStanza.get(stanza.index);
    return found ? copyMeasured(found) : { lines: [], totalHeight: 0 };
  }
  return layOutPoemLines(input).get(stanza.index) ?? { lines: [], totalHeight: 0 };
}

function layOutPoemLines(input: VerseLinesInput): Map<number, MeasuredBlock> {
  const { style, measureMaxWidth: measure, settings, direction } = input;
  const fonts = {
    normal: style.fontString,
    bold: style.boldFontString ?? style.fontString,
    italic: style.italicFontString ?? style.fontString,
    boldItalic: style.boldItalicFontString ?? style.fontString,
  };
  const lineHeight = style.lineHeightPx;
  const base: MeasureBlockOptions = memoizeMeasureOptions({
    textAlign: 'left',
    direction,
    hyphenate: style.hyphenate,
    ...(style.hyphenationZonePx !== undefined ? { hyphenationZonePx: style.hyphenationZonePx } : {}),
  });
  const measureSpans = (spans: InlineSpan[], width: number, options: MeasureBlockOptions): VDTLine[] => (input.cache
    ? cachedMeasureRichBlock(spans, fonts.normal, fonts.bold, fonts.italic, fonts.boldItalic, width, lineHeight, options, input.cache)
    : measureRichBlock(spans, fonts.normal, fonts.bold, fonts.italic, fonts.boldItalic, width, lineHeight, options)).lines;
  const widthOf = (line: VDTLine | undefined): number => (line?.segments ?? []).reduce((s, seg) => s + seg.width, 0);
  const space = normalSpaceWidthFor(fonts.normal);
  /** An empty line of verse (#1868): one segment without text or width. */
  const emptyLine = (): VDTLine => ({
    text: '',
    bbox: createBoundingBox(0, 0, 0, lineHeight),
    baseline: 0,
    hyphenated: false,
    segments: [{ kind: 'text', text: '', width: 0, inserted: true }],
  });

  // How a line too wide for the measure is broken: at word spaces, the
  // turnovers in from its start (`hang`), or set behind the mark flush
  // with the end side (`right`).
  const markSeg = (): VDTLineSegment => {
    const seg: VDTLineSegment = { kind: 'text', text: settings.turnoverMark, width: 0, inserted: true };
    seg.width = textWidth(seg.text, pickSpanFont(false, false, fonts.normal, fonts.bold, fonts.italic, fonts.boldItalic), false);
    return seg;
  };
  const turnoverLines = (spans: InlineSpan[], indent: number): VDTLine[] => {
    const room = Math.max(1, measure - indent);
    const rest = settings.turnover === 'right'
      ? Math.min(markSeg().width + space, room / 2)
      : Math.min(settings.hangPx, room / 2);
    return measureSpans(spans, room, { ...base, ...input.rules, lineIndentsPx: [0, rest] });
  };

  // The poem's lines in order, each with its natural width and indent: a
  // stepped line starts a word space past the end of the line above (its
  // last turnover's end), or flush with the end side when it would not fit.
  // A line too wide by no more than its word spaces can give is set
  // tightened to the room left (`tight`), and its width is that room.
  interface Row { spans: InlineSpan[]; line: VDTLine | undefined; width: number; indent: number; stanza: number; stepped: boolean; empty: boolean; tight?: { segments: VDTLineSegment[]; ratio: number }; turnover?: VDTLine[] }
  const rows: Row[] = [];
  const lastStanzaFlag = new Map<number, boolean>();
  let prevEnd = 0;
  for (const block of input.poem) {
    const st = block.verse?.stanza;
    if (!st) continue;
    lastStanzaFlag.set(st.index, st.last === true);
    stanzaRows(block.spans).forEach((spans, i) => {
      const info = st.lines[i] ?? { indent: 0 };
      const empty = info.empty === true || spans.length === 0;
      const line = empty ? emptyLine() : measureSpans(spans, ONE_LINE, base)[0];
      let width = widthOf(line);
      // An indent past half the measure would leave its turnovers no room.
      let indent = Math.min(info.indent * settings.indentStepPx, measure / 2);
      if (info.stepped && rows.length > 0) indent = Math.max(0, Math.min(prevEnd + space, measure - width));
      const tight = settings.tighten && line && indent + width > measure + 0.01
        ? tightenedSegments(line.segments ?? [], indent + width - measure, input.minWordSpacing)
        : undefined;
      if (tight) width = measure - indent;
      let turnover: VDTLine[] | undefined;
      if (indent + width <= measure + 0.01) {
        prevEnd = indent + width;
      } else {
        turnover = turnoverLines(spans, indent);
        const last = turnover[turnover.length - 1];
        prevEnd = !last || turnover.length < 2
          ? Math.min(measure, indent + widthOf(last))
          : settings.turnover === 'right' ? measure : indent + last.bbox.x + widthOf(last);
      }
      rows.push({ spans, line, width, indent, stanza: st.index, stepped: info.stepped === true && i > 0, empty, ...(tight ? { tight } : {}), ...(turnover ? { turnover } : {}) });
    });
  }

  // The poem's block: as wide as its longest line (the measure when one
  // turns over), centred or flush with the start.
  const poemWidth = rows.reduce((w, r) => Math.max(w, Math.min(measure, r.indent + r.width)), 0);
  const x0 = settings.align === 'center' ? Math.max(0, (measure - poemWidth) / 2) : 0;
  const same = direction === input.frameDirection;
  /** Flow x of a line `width` wide starting `start` px from the poem's
   *  start side. */
  const place = (start: number, width: number): number => (same ? start : Math.max(0, measure - start - width));

  const baselineOffset = lineBaselineOffset(lineHeight, fonts.normal);
  const byStanzaLines = new Map<number, VDTLine[]>();
  const push = (lines: VDTLine[], line: VDTLine, segments: VDTLineSegment[], start: number, verseLine: NonNullable<VDTLine['verseLine']>) => {
    const y = lines.length * lineHeight;
    const width = segments.reduce((s, seg) => s + seg.width, 0);
    const { verse: _bayt, measure: _measure, isLastLine: _last, ...rest } = line;
    void _bayt;
    void _measure;
    void _last;
    lines.push({
      ...rest,
      segments,
      bbox: createBoundingBox(place(start, width), y, width, lineHeight),
      baseline: y + baselineOffset,
      isLastLine: false,
      verseLine,
    });
  };
  rows.forEach((row, i) => {
    let lines = byStanzaLines.get(row.stanza);
    if (!lines) byStanzaLines.set(row.stanza, (lines = []));
    const verseLine = (turnover: boolean) => ({ stanza: row.stanza, line: i, turnover, ...(!turnover && row.stepped ? { stepped: true as const } : {}), ...(!turnover && row.indent > 0 ? { indent: row.indent } : {}), ...(row.empty ? { empty: true as const } : {}) });
    if (row.tight && row.line) {
      push(lines, row.line, row.tight.segments, x0 + row.indent, { ...verseLine(false), spaceRatio: row.tight.ratio });
      return;
    }
    if (row.indent + row.width <= measure + 0.01) {
      const line = row.line;
      if (line) push(lines, line, line.segments ?? [], x0 + row.indent, verseLine(false));
      return;
    }
    // Turned over: the block spans the measure (x0 is 0).
    (row.turnover ?? turnoverLines(row.spans, row.indent)).forEach((line, k) => {
      const segments = line.segments ?? [];
      if (k === 0) {
        push(lines, line, segments, row.indent, verseLine(false));
      } else if (settings.turnover === 'right') {
        // Flush with the end side, behind the mark, which stands on the
        // turnover's start side (the left of a left-to-right poem).
        const marked = [markSeg(), ...segments];
        const width = marked.reduce((s, seg) => s + seg.width, 0);
        const inner = line.order && line.order.length === segments.length ? line.order.map((o) => o + 1) : segments.map((_, j) => j + 1);
        const order = direction === 'rtl' ? [...inner, 0] : [0, ...inner];
        const { order: _order, ...unordered } = line;
        void _order;
        push(lines, order.every((v, j) => v === j) ? unordered : { ...unordered, order }, marked, Math.max(row.indent, measure - width), verseLine(true));
      } else {
        push(lines, line, segments, row.indent + line.bbox.x, verseLine(true));
      }
    });
  });

  const out = new Map<number, MeasuredBlock>();
  for (const [stanzaIdx, lines] of byStanzaLines) {
    // The last line of a stanza another follows: copied text leaves a blank
    // line under it.
    if (lines.length > 0) {
      const last = lines[lines.length - 1]!;
      last.isLastLine = true;
      if (!lastStanzaFlag.get(stanzaIdx)) last.verseLine = { ...last.verseLine!, stanzaEnd: true };
    }
    out.set(stanzaIdx, { lines, totalHeight: lines.length * lineHeight });
  }
  return out;
}

/**
 * The places of a stanza's lines once their source ranges are stamped
 * (`stampSourceRanges`): in the editing layout, the spaces typed at a
 * line's end hang after it (#1860); an empty line (#1868), with or
 * without the option, stands where its backslash does, which the line
 * feed after it maps to, or where the stanza's text ends when it is the
 * last (`ContentBlock.breakEnd`); the last line then runs to the end of
 * the stanza's range (#1875).
 * `plain` is the text the lines' plain offsets index, `prefixLen`
 * characters longer than `raw`'s.
 */
export function stampVerseLineEnds(lines: VDTLine[], plain: string, raw: ContentBlock, bodyOffset: number, font: string, prefixLen: number): void {
  if (raw.editing) stampHangingSpaces(lines, plain, raw, bodyOffset, font, 0);
  for (const line of lines) {
    if (!line.verseLine?.empty || line.plainStart === undefined) continue;
    const idx = line.plainStart - prefixLen;
    const at = (idx >= 0 && idx < raw.sourceMap.length ? raw.sourceMap[idx]! : raw.breakEnd ?? raw.sourceEnd) + bodyOffset;
    line.sourceStart = at;
    line.sourceEnd = at;
  }
  // The last line of a stanza whose text a backslash ends runs on to the
  // end of the stanza's range, as a last line that ends in text does:
  // past its backslash, and to the closing fence in the poem's last
  // stanza (#1875). The block's range is its lines'.
  const last = lines[lines.length - 1];
  if (raw.breakEnd !== undefined && last?.sourceEnd !== undefined) last.sourceEnd = raw.sourceEnd + bodyOffset;
}
