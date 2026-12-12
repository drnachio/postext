/**
 * Adapter between the bold/italic/math-aware "rich token" stream produced
 * by the measure pipeline and the Knuth-Plass item stream, plus
 * reconstruction of VDT lines from the optimal breakpoint sequence.
 */

import { justifiedSpaceRatios } from '../measure/spaceRatios.js';
import type { VDTAnnotationRun, VDTChip, VDTLine, VDTLineSegment, VDTSegmentMarks, VDTSwatch, VDTSegmentCharStyle } from '../vdt.js';
import { createBoundingBox } from '../vdt.js';
import type { TextAlign } from '../types.js';
import type { KPItem, RichTokenMeta } from './types.js';
import { HYPHEN_PENALTY, KP_INFINITY, MAX_STRETCH } from './constants.js';
import { cleanSoftHyphens } from './utils.js';
import { trimChipLineEdges } from '../measure/chipEdges.js';
import { lineTracking, trackSegments } from './tracking.js';
import { graphemeCount } from '../measure/graphemes.js';
import { endsInsideGeminate, withLineEndHyphen } from '../measure/geminate.js';
import { joiningScriptIn } from '../measure/rtl/joining.js';
import { pieceScriptContext } from '../measure/script.js';
import { runLanguageOf, spaceBreakDemerits, type SpaceBreakCosts } from './spaceBreaks.js';

interface RichBreakPoint {
  charIndex: number;
  widthBefore: number;
  /** A hard hyphen the word carries: the line ends as it is, no hyphen added. */
  bare?: boolean;
  /** No hyphenation point (between ideographs): nothing added, no penalty. */
  free?: boolean;
  /** For the greedy breaker only (after a dash): not a break here. */
  greedyOnly?: boolean;
  /** A soft hyphen typed in the text: never held back by a hyphenation
   *  zone. */
  author?: boolean;
  /** A free break next to a CJK character: the line is not hyphenated. */
  cjk?: boolean;
  /** A free break at a zero-width space the author typed. */
  zeroWidth?: boolean;
  /** Inside a Catalan `l·l`: the hyphen replaces the middle dot, this wide. */
  replacesWidth?: number;
  /** What the rest of the word, opening the next line as a text of its
   *  own, is wider than the pieces after this break (#770, see
   *  `measure/rich.ts`). */
  restShift?: number;
}

interface RichToken {
  text: string;
  bold: boolean;
  italic: boolean;
  /** Part of a caption's numbered label ("Figure 1.7. "): painted in the
   *  label's colour (`VDTLineSegment.captionLabel`). */
  captionLabel?: boolean;
  /** A space inside inline code: no stretch, no shrink (see
   *  `measure/rich.ts`). */
  fixedGlue?: true;
  script?: 'sup' | 'sub';
  scriptFont?: string;
  baselineShift?: number;
  /** An inline footnote marker's own font (see `measure/rich.ts`). */
  markerFont?: string;
  /** A footnote marker in the line gap, and the shift of one flush right of
   *  a vertical line (see `measure/rich.ts`). */
  sideRuns?: VDTAnnotationRun[];
  markerShift?: number;
  /** The unslanted face of Arabic words in a slanted style (see
   *  `measure/rich.ts`). */
  faceFont?: string;
  /** One of a subscript and a superscript set over each other (see
   *  `stackedScriptPairs` in `measure/rich.ts`): the `first` has width 0,
   *  the `second` the pair's advance. */
  stacked?: 'first' | 'second';
  /** Small capitals: flagged on the segment, which the measurer splits into
   *  capital runs once the lines are built (see `measure/rich.ts`). */
  smallCaps?: boolean;
  /** The language of the run the token is of (see `measure/rich.ts`):
   *  its spaces take that language's word ties (#2012). */
  hyphenLang?: string;
  kind: 'text' | 'space';
  width: number;
  breakPoints?: RichBreakPoint[];
  hyphenWidth?: number;
  mathRender?: import('../math/types.js').MathRender;
  refResourceId?: string;
  refAnchor?: true;
  refPageIndex?: number;
  /** A later piece of a reference label that breaks at its spaces (#702,
   *  see `measure/rich.ts`). */
  refContinues?: true;
  footnoteId?: string;
  /** A bibliography label's space (#290, see `measure/rich.ts`). */
  labelTab?: 'lead' | 'gap';
  /** An inline colour swatch (atomic square; see `measure/rich.ts`). */
  swatch?: VDTSwatch;
  /** An inline chip (atomic box; see `measure/rich.ts`). */
  chip?: VDTChip;
  /** Chinese marks on the token's text (#193). */
  cjkMarks?: VDTSegmentMarks;
  /** A character style run and its tracking (see `measure/rich.ts`). */
  charStyle?: VDTSegmentCharStyle;
  charTracking?: number;
  /** Characters the layout added (a book title's 《》). */
  inserted?: boolean;
  /** Bare break points (URL joints): no hyphen is appended at the break. */
  bareBreaks?: boolean;
  /** Ends on a closed dash the next, touching token follows: a free break
   *  after it (see `markDashJoins` in `measure/rich.ts`). */
  dashJoin?: boolean;
  /** Vertical text: a `:tcy[…]` cell, a `:upright[…]` or `:sideways[…]`
   *  run (see `measure/rich.ts`). */
  tcy?: true;
  orientation?: 'upright' | 'sideways';
  /** Styled runs of one word of a joining script (see `measure/rich.ts`). */
  runs?: { text: string; bold?: boolean; italic?: boolean }[];
  /** How far kashidas may widen this word, px (`measure/rtl/kashida.ts`). */
  kashida?: number;
  /** The script a word with no letter is shaped in (#725, see
   *  `measure/rich.ts`). */
  scriptContext?: import('../measure/script.js').ScriptContext;
  /** A word with a letter that may be set in pieces with none: the script
   *  in force where it starts (see `measure/rich.ts`). */
  wordScript?: import('../measure/script.js').ScriptContext;
}

export function richTokensToItems(
  tokens: RichToken[],
  normalSpaceWidth: number,
  maxStretchRatio: number,
  minShrinkRatio: number,
  /** A break after a compound's hyphen opens the next line with a hyphen
   *  too (`MeasureBlockOptions.repeatHyphen`): its penalty carries that
   *  hyphen as post-break width. */
  repeatHyphen = false,
  /** Give each box the text it paints (`KPBox.text`), for stacks (#1463):
   *  only while they are avoided, so the common path allocates nothing. */
  withText = false,
  /** What a break costs at a word space before a numbered citation or
   *  around a lone operator (#1519): only while one is avoided. */
  spaceCosts?: SpaceBreakCosts,
): KPItem[] {
  const items: KPItem[] = [];
  const stretchPerSpace = normalSpaceWidth * (maxStretchRatio - 1);
  const shrinkPerSpace = normalSpaceWidth * (1 - minShrinkRatio);
  const ruled = spaceCosts ? spaceBreakDemerits(tokens.map((t) => t.text), (t) => tokens[t]!.kind === 'space' && !tokens[t]!.fixedGlue, spaceCosts, runLanguageOf(tokens)) : undefined;

  for (let t = 0; t < tokens.length; t++) {
    const token = tokens[t]!;
    const meta: RichTokenMeta = {
      bold: token.bold,
      italic: token.italic,
      originalTokenIndex: t,
    };

    if (token.kind === 'space') {
      items.push({
        type: 'glue',
        width: token.width,
        // A space inside inline code keeps its width (#845).
        stretch: token.fixedGlue ? 0 : stretchPerSpace,
        shrink: token.fixedGlue ? 0 : shrinkPerSpace,
        sourceIndex: t,
        meta: { ...meta },
        ...(ruled?.has(t) ? { breakDemerits: ruled.get(t)! } : {}),
      });
      continue;
    }

    // Characters tracking spreads: none on a formula or a swatch, nor on a
    // word of a joining script (its letters connect; see
    // `measure/rtl/joining.ts`); a chip paints its own runs, so its line takes
    // no tracking at all.
    // Two stacked scripts advance as far as the wider one: the first
    // counts no character, the second the longer run's (see `trackSegments`).
    const atomic = token.mathRender !== undefined || token.swatch !== undefined || token.chip !== undefined || joiningScriptIn(token.text);
    const stackedChars = token.stacked === 'first'
      ? 0
      : token.stacked === 'second' ? Math.max(graphemeCount(token.text), graphemeCount(tokens[t - 1]?.text ?? '')) : undefined;
    const tracking = (from: number, to: number): { chars: number; noTracking?: true } => (
      token.chip ? { chars: 0, noTracking: true } : { chars: atomic ? 0 : stackedChars ?? graphemeCount(token.text.slice(from, to)) }
    );
    // What stacks compare (#1463): no text for a formula, a swatch or a
    // chip (an edge reaching one is not compared, nor read by its TeX
    // source), nothing for a footnote marker.
    const opaque = token.mathRender !== undefined || token.swatch !== undefined || token.chip !== undefined;
    const textOf = (from: number, to?: number): { text?: string } => (
      !withText || opaque ? {} : { text: token.footnoteId !== undefined ? '' : token.text.slice(from, to) }
    );

    // Text token — may have soft-hyphen break points (the greedy breaker's
    // own ones left out: Knuth–Plass breaks there on neither path)
    const breakPoints = token.breakPoints?.filter((bp) => !bp.greedyOnly);
    if (breakPoints && breakPoints.length > 0) {
      const hyphenW = token.hyphenWidth ?? 0;
      let prevCharIndex = 0;
      let prevWidth = 0;

      for (let bp = 0; bp < breakPoints.length; bp++) {
        const breakPoint = breakPoints[bp]!;
        const fragmentWidth = breakPoint.widthBefore - prevWidth;

        // Box for the fragment before this break point
        items.push({
          type: 'box',
          width: fragmentWidth,
          sourceIndex: t,
          meta: { ...meta, subStart: prevCharIndex, subEnd: breakPoint.charIndex },
          ...tracking(prevCharIndex, breakPoint.charIndex),
          ...textOf(prevCharIndex, breakPoint.charIndex),
        });

        // Penalty at the break: a soft hyphen adds one, a hard hyphen the
        // word carries ends the line as it is, and a break between
        // ideographs costs nothing and adds nothing.
        // The rest of the word as the text that opens the next line (#770).
        const rest = breakPoint.restShift !== undefined ? { postShift: breakPoint.restShift } : {};
        items.push(breakPoint.free
          ? {
            type: 'penalty', width: 0, penalty: 0, flagged: false, sourceIndex: t, meta: { ...meta, free: true, ...(breakPoint.cjk ? { cjk: true } : {}) }, ...rest,
            // A zero-width space the author typed: stacks read the words on
            // either side apart (#1463).
            ...(withText && breakPoint.zeroWidth ? { separates: true } : {}),
          }
          : {
            type: 'penalty',
            width: breakPoint.bare ? 0 : hyphenW - (token.bareBreaks ? 0 : breakPoint.replacesWidth ?? 0),
            penalty: HYPHEN_PENALTY,
            flagged: true,
            sourceIndex: t,
            meta: {
              ...meta,
              ...(breakPoint.bare ? { bare: true } : {}),
              ...(breakPoint.replacesWidth !== undefined ? { replacesWidth: breakPoint.replacesWidth } : {}),
            },
            // The hyphen a syllable break adds (a URL joint adds none).
            ...(breakPoint.bare || token.bareBreaks ? {} : { chars: 1 }),
            // A dictionary syllable: the hyphenation zone of ragged text
            // governs it (the author's soft hyphens and the word's own
            // joints always break).
            ...(breakPoint.bare || token.bareBreaks || breakPoint.author ? {} : { zoned: true }),
            // The compound's hyphen, repeated at the start of the next line.
            ...(repeatHyphen && breakPoint.bare && !token.bareBreaks ? { postWidth: hyphenW, postChars: 1 } : {}),
            ...rest,
          });

        prevCharIndex = breakPoint.charIndex;
        prevWidth = breakPoint.widthBefore;
      }

      // Final fragment after last break point
      items.push({
        type: 'box',
        width: token.width - prevWidth,
        sourceIndex: t,
        meta: { ...meta, subStart: prevCharIndex, subEnd: token.text.length },
        ...tracking(prevCharIndex, token.text.length),
        ...textOf(prevCharIndex),
      });
    } else {
      // Simple text token without break points (an Arabic word has none:
      // it may stretch by its kashidas instead, `KPBox.stretch`).
      items.push({
        type: 'box',
        width: token.width,
        sourceIndex: t,
        meta: { ...meta, subStart: 0, subEnd: token.text.length },
        ...tracking(0, token.text.length),
        ...textOf(0),
        ...(token.kashida ? { stretch: token.kashida } : {}),
      });
    }

    // A closed dash that ends this run, the next run touching it: the line
    // may end on the dash, as after one inside a word.
    if (token.dashJoin) {
      items.push({ type: 'penalty', width: 0, penalty: 0, flagged: false, sourceIndex: t, meta: { ...meta, free: true } });
    }
  }

  // Final-line glue + forced break
  items.push({
    type: 'glue',
    width: 0,
    stretch: MAX_STRETCH,
    shrink: 0,
    sourceIndex: -1,
  });
  items.push({
    type: 'penalty',
    width: 0,
    penalty: -KP_INFINITY,
    flagged: false,
    sourceIndex: -1,
  });

  return items;
}

export function reconstructRichLines(
  items: KPItem[],
  breaks: number[],
  tokens: RichToken[],
  lineHeightPx: number,
  lineWidthFn: (lineIndex: number) => number,
  lineIndentFn: (lineIndex: number) => number,
  normalSpaceWidth: number,
  textAlign: TextAlign,
  /** `KPOptions.trackingPerChar` the breaks were found with: each line
   *  takes the tracking the breaker counted on (`VDTLine.letterSpacing`). */
  trackingPerChar = 0,
  /** How far below its top each line has its baseline
   *  (`lineBaselineOffset`); 0.8 of the line height by default. */
  baselineOffsetPx = lineHeightPx * 0.8,
  /** A document shaped in its own language (#770): the widths of the
   *  pieces a line opens with when it starts inside a word, measured as
   *  the text painted. The rest of token `tokenIndex` from its character
   *  `from`, `lead` (the repeated hyphen of a compound, or nothing)
   *  before it, cut at `cuts` (offsets into the token, ascending): each
   *  piece as that text grew by it. Asked only after a break whose penalty
   *  carries `postShift`, so the pieces add up to what the breaker counted. */
  restPieces?: (tokenIndex: number, from: number, cuts: readonly number[], lead: string) => number[],
): VDTLine[] {
  const lines: VDTLine[] = [];
  let lineStart = 0;

  for (let li = 0; li < breaks.length; li++) {
    const breakAt = breaks[li]!;
    const isLastLine = li === breaks.length - 1;
    const lineIndent = lineIndentFn(li);
    const lineMaxWidth = lineWidthFn(li);
    // The break before this line repeats the compound's hyphen here.
    const before = items[lineStart - 1];
    const repeated = before?.type === 'penalty' && (before.postWidth ?? 0) > 0 ? before.postWidth! : 0;

    const breakItem = items[breakAt]!;
    // A break between ideographs ends the line inside a run, like a
    // hyphenation point, but adds no hyphen.
    const freeBreak = breakItem.type === 'penalty' && (breakItem.meta as RichTokenMeta | undefined)?.free === true;
    // …but one next to a CJK character is no hyphenation point at all.
    const cjkBreak = freeBreak && (breakItem.meta as RichTokenMeta | undefined)?.cjk === true;
    const hyphenated = breakItem.type === 'penalty' && (breakItem.flagged || (freeBreak && !cjkBreak));

    const lineSegments: (VDTLineSegment & { smallCaps?: boolean })[] = [];
    const textParts: string[] = [];

    // The line opens with the rest of a word broken at the line before:
    // its pieces are as wide as that rest grows by them, set as a text of
    // its own (#770). `restWidths` maps their boxes to those widths.
    const breakMeta0 = breakItem.meta as RichTokenMeta | undefined;
    let restWidths: Map<number, number> | undefined;
    // The repeated hyphen was measured with the rest it opens.
    let restLed = false;
    // The line also ends inside that word, at the dot of an `l·l`, and its
    // last piece was measured without the dot.
    let restDotOut = false;
    if (restPieces && before?.type === 'penalty' && before.postShift !== undefined) {
      const tokenIndex = (before.meta as RichTokenMeta).originalTokenIndex;
      const boxes: number[] = [];
      const cuts: number[] = [];
      let j = lineStart;
      for (; j < breakAt && items[j]!.sourceIndex === tokenIndex; j++) {
        const it = items[j]!;
        const meta = it.meta as RichTokenMeta | undefined;
        if (it.type !== 'box' || meta?.subEnd === undefined) continue;
        boxes.push(j);
        cuts.push(meta.subEnd);
      }
      if (boxes.length > 0) {
        const token = tokens[tokenIndex]!;
        const endsInside = j === breakAt && breakItem.type === 'penalty' && breakItem.sourceIndex === tokenIndex;
        if (endsInside && breakItem.flagged && !token.bareBreaks && !breakMeta0?.bare && breakMeta0?.replacesWidth !== undefined
          && endsInsideGeminate(token.text.slice(0, cuts[cuts.length - 1]!))) {
          cuts[cuts.length - 1]!--;
          restDotOut = true;
        }
        const from = (items[boxes[0]!]!.meta as RichTokenMeta).subStart ?? 0;
        restLed = repeated > 0;
        const widths = restPieces(tokenIndex, from, cuts, restLed ? '-' : '');
        restWidths = new Map(boxes.map((box, k) => [box, widths[k]!]));
      }
    }

    for (let j = lineStart; j < breakAt; j++) {
      const it = items[j]!;
      if (it.sourceIndex < 0) continue;
      const meta = it.meta as RichTokenMeta | undefined;

      if (it.type === 'box' && meta) {
        const token = tokens[meta.originalTokenIndex]!;
        const subText = meta.subStart !== undefined && meta.subEnd !== undefined
          ? token.text.slice(meta.subStart, meta.subEnd)
          : token.text;
        const cleanText = cleanSoftHyphens(subText);
        // A piece with no letter of a word that has one (`10.1006/` of a
        // DOI) is painted in the script it has inside the word (#725).
        const pieceScript = token.scriptContext
          ?? (token.wordScript !== undefined && meta.subStart !== undefined && meta.subEnd !== undefined
            ? pieceScriptContext(token.text, meta.subStart, meta.subEnd, token.wordScript)
            : undefined);
        // The fields in the order the segment has always had them, each set
        // only where the token has it (#1633): a row of spreads, one per
        // field, copied an empty object for nearly every one of them on
        // every word of every line. A field set twice keeps its first place.
        const segment: VDTLineSegment & { smallCaps?: boolean } = {
          kind: token.mathRender ? 'math' : token.swatch ? 'swatch' : token.chip ? 'chip' : 'text',
          text: cleanText,
          width: restWidths?.get(j) ?? it.width,
          bold: meta.bold || undefined,
          italic: meta.italic || undefined,
        };
        if (token.captionLabel) segment.captionLabel = true;
        if (token.mathRender) segment.mathRender = token.mathRender;
        if (token.swatch) segment.swatch = token.swatch;
        if (token.chip) segment.chip = token.chip;
        if (token.refResourceId !== undefined) {
          segment.refResourceId = token.refResourceId;
          if (token.refAnchor) segment.refAnchor = true;
          if (token.refPageIndex !== undefined) segment.refPageIndex = token.refPageIndex;
          if (token.refContinues) segment.refContinues = true;
        }
        if (token.footnoteId !== undefined) segment.footnoteId = token.footnoteId;
        if (token.labelTab) segment.labelTab = true;
        if (token.script) {
          segment.script = token.script;
          segment.fontString = token.scriptFont;
          segment.baselineShift = token.baselineShift;
        }
        if (token.markerFont && !token.script) segment.fontString = token.markerFont;
        if (token.sideRuns) segment.sideMarker = { runs: token.sideRuns };
        if (token.markerShift !== undefined) segment.baselineShift = token.markerShift;
        if (token.faceFont && !token.script) segment.fontString = token.faceFont;
        if (token.stacked === 'first') segment.stacked = true;
        if (token.smallCaps) segment.smallCaps = true;
        if (token.tcy) segment.tcy = true;
        if (token.orientation) segment.orientation = token.orientation;
        if (token.cjkMarks) segment.cjkMarks = token.cjkMarks;
        if (token.charStyle) segment.charStyle = token.charStyle;
        if (token.charTracking !== undefined) segment.tracking = token.charTracking;
        if (token.inserted) segment.inserted = true;
        if (token.runs) segment.runs = token.runs;
        if (pieceScript) segment.scriptContext = pieceScript;
        lineSegments.push(segment);
        textParts.push(cleanText);
      } else if (it.type === 'glue' && meta) {
        const token = tokens[meta.originalTokenIndex]!;
        lineSegments.push({
          kind: 'space',
          text: token.text,
          width: it.width,
          ...(token.captionLabel ? { captionLabel: true } : {}),
          // A space inside a reference label (#702) is of the reference.
          ...(token.refResourceId !== undefined ? { refResourceId: token.refResourceId, ...(token.refAnchor ? { refAnchor: true as const } : {}), ...(token.refPageIndex !== undefined ? { refPageIndex: token.refPageIndex } : {}), refContinues: true } : {}),
        });
        textParts.push(token.text);
      }
    }

    // Trim trailing spaces
    while (lineSegments.length > 0 && lineSegments[lineSegments.length - 1]!.kind === 'space') {
      lineSegments.pop();
      textParts.pop();
    }

    // The repeated hyphen opens the line, on the tail of the compound.
    const opensRepeated = repeated > 0 && lineSegments[0]?.kind === 'text';
    if (opensRepeated) {
      lineSegments[0] = { ...lineSegments[0]!, text: `-${lineSegments[0]!.text}`, width: lineSegments[0]!.width + (restLed ? 0 : repeated) };
      textParts[0] = `-${textParts[0]}`;
    }

    // If hyphenated, append '-' to the last text segment — unless the break
    // is a bare one inside a URL, or between ideographs, which ends the
    // line as it is.
    const breakMeta = breakItem.meta as RichTokenMeta | undefined;
    const breakToken = breakMeta ? tokens[breakMeta.originalTokenIndex] : undefined;
    if (hyphenated && !freeBreak && lineSegments.length > 0 && !breakToken?.bareBreaks && !breakMeta?.bare) {
      const hyphenW = breakToken?.hyphenWidth ?? 0;
      const lastIdx = lineSegments.length - 1;
      const last = lineSegments[lastIdx]!;
      if (last.kind === 'text' && last.refResourceId === undefined && last.footnoteId === undefined) {
        const geminate = breakMeta?.replacesWidth !== undefined && endsInsideGeminate(last.text);
        const text = geminate ? withLineEndHyphen(last.text) : last.text + '-';
        lineSegments[lastIdx] = {
          ...last,
          text,
          width: last.width + hyphenW - (geminate && !restDotOut ? breakMeta!.replacesWidth! : 0),
        };
        textParts[textParts.length - 1] = text;
      }
    }

    const lineText = textParts.join('');
    const segments = trimChipLineEdges(lineSegments);
    // Tracking the breaker counted on for this line, spread on its letters.
    const tracking = trackingPerChar > 0 ? lineTracking(items, lineStart, breakAt, lineMaxWidth, trackingPerChar) : 0;
    if (tracking !== 0) trackSegments(segments, tracking);
    const contentWidth = segments.reduce((s, seg) => s + seg.width, 0);

    // The line's word spacing: as painted, and as the breaker bounds it.
    const spaceRatios = textAlign === 'justify' && !isLastLine ? justifiedSpaceRatios(segments, lineMaxWidth, normalSpaceWidth) : {};

    lines.push({
      text: lineText,
      bbox: createBoundingBox(lineIndent, li * lineHeightPx, contentWidth, lineHeightPx),
      baseline: li * lineHeightPx + baselineOffsetPx,
      hyphenated,
      // The line ends on a hyphen the word carries (EF-140).
      ...(hyphenated && breakMeta?.bare ? { hardHyphen: true } : {}),
      ...(opensRepeated ? { repeatedHyphen: true } : {}),
      segments,
      isLastLine,
      ...spaceRatios,
      ...(tracking !== 0 ? { letterSpacing: tracking } : {}),
    });

    lineStart = breakAt + 1;
  }

  return lines;
}
