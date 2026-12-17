/**
 * Adapter between the bold/italic/math-aware "rich token" stream produced
 * by the measure pipeline and the Knuth-Plass item stream, plus
 * reconstruction of VDT lines from the optimal breakpoint sequence.
 */

import { justifiedSpaceRatios } from '../measure/spaceRatios.js';
import type { VDTAnnotationRun, VDTChip, VDTLine, VDTLineSegment, VDTSegmentMarks, VDTSwatch, VDTSegmentCharStyle } from '../vdt.js';
import { createBoundingBox } from '../vdt.js';
import type { TextAlign } from '../types.js';
import type { KPBox, KPGlue, KPItem, KPPenalty, RichTokenMeta } from './types.js';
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
    const bold = token.bold;
    const italic = token.italic;

    if (token.kind === 'space') {
      const glue: KPGlue = {
        type: 'glue',
        width: token.width,
        // A space inside inline code keeps its width (#845).
        stretch: token.fixedGlue ? 0 : stretchPerSpace,
        shrink: token.fixedGlue ? 0 : shrinkPerSpace,
        sourceIndex: t,
        meta: { bold, italic, originalTokenIndex: t },
      };
      if (ruled !== undefined) {
        const bd = ruled.get(t);
        if (bd !== undefined) glue.breakDemerits = bd;
      }
      items.push(glue);
      continue;
    }

    // Characters tracking spreads: none on a formula or a swatch, nor on a
    // word of a joining script (its letters connect; see
    // `measure/rtl/joining.ts`); a chip paints its own runs, so its line takes
    // no tracking at all.
    // Two stacked scripts advance as far as the wider one: the first
    // counts no character, the second the longer run's (see `trackSegments`).
    const tokenText = token.text;
    const textLen = tokenText.length;
    const hasChip = token.chip !== undefined;
    const opaque = hasChip || token.mathRender !== undefined || token.swatch !== undefined;
    const atomic = opaque || joiningScriptIn(tokenText);
    const stackedChars = token.stacked === 'first'
      ? 0
      : token.stacked === 'second' ? Math.max(graphemeCount(tokenText), graphemeCount(tokens[t - 1]?.text ?? '')) : undefined;
    const emitText = withText && !opaque;
    const isFootnote = token.footnoteId !== undefined;

    // Text token — may have soft-hyphen break points (the greedy breaker's
    // own ones left out: Knuth–Plass breaks there on neither path)
    const rawBps = token.breakPoints;
    let hasBreakPoints = false;
    if (rawBps !== undefined && rawBps.length > 0) {
      for (let k = 0; k < rawBps.length; k++) {
        if (!rawBps[k]!.greedyOnly) { hasBreakPoints = true; break; }
      }
    }
    if (hasBreakPoints) {
      const hyphenW = token.hyphenWidth ?? 0;
      const bareBreaks = token.bareBreaks === true;
      let prevCharIndex = 0;
      let prevWidth = 0;

      for (let bp = 0; bp < rawBps!.length; bp++) {
        const breakPoint = rawBps![bp]!;
        if (breakPoint.greedyOnly) continue;
        const charIndex = breakPoint.charIndex;
        const fragmentWidth = breakPoint.widthBefore - prevWidth;

        // Box for the fragment before this break point
        const box: KPBox = {
          type: 'box',
          width: fragmentWidth,
          sourceIndex: t,
          meta: { bold, italic, originalTokenIndex: t, subStart: prevCharIndex, subEnd: charIndex },
          chars: hasChip || atomic ? 0 : (stackedChars ?? graphemeCount(tokenText.slice(prevCharIndex, charIndex))),
        };
        if (hasChip) box.noTracking = true;
        if (emitText) box.text = isFootnote ? '' : tokenText.slice(prevCharIndex, charIndex);
        items.push(box);

        // Penalty at the break: a soft hyphen adds one, a hard hyphen the
        // word carries ends the line as it is, and a break between
        // ideographs costs nothing and adds nothing.
        // The rest of the word as the text that opens the next line (#770).
        if (breakPoint.free) {
          const pMeta: RichTokenMeta = { bold, italic, originalTokenIndex: t, free: true };
          if (breakPoint.cjk) pMeta.cjk = true;
          const pen: KPPenalty = { type: 'penalty', width: 0, penalty: 0, flagged: false, sourceIndex: t, meta: pMeta };
          if (breakPoint.restShift !== undefined) pen.postShift = breakPoint.restShift;
          // A zero-width space the author typed: stacks read the words on
          // either side apart (#1463).
          if (withText && breakPoint.zeroWidth) pen.separates = true;
          items.push(pen);
        } else {
          const bare = breakPoint.bare === true;
          const pMeta: RichTokenMeta = { bold, italic, originalTokenIndex: t };
          if (bare) pMeta.bare = true;
          if (breakPoint.replacesWidth !== undefined) pMeta.replacesWidth = breakPoint.replacesWidth;
          const pen: KPPenalty = {
            type: 'penalty',
            width: bare ? 0 : hyphenW - (bareBreaks ? 0 : breakPoint.replacesWidth ?? 0),
            penalty: HYPHEN_PENALTY,
            flagged: true,
            sourceIndex: t,
            meta: pMeta,
          };
          // The hyphen a syllable break adds (a URL joint adds none).
          if (!bare && !bareBreaks) pen.chars = 1;
          // A dictionary syllable: the hyphenation zone of ragged text
          // governs it (the author's soft hyphens and the word's own
          // joints always break).
          if (!bare && !bareBreaks && !breakPoint.author) pen.zoned = true;
          // The compound's hyphen, repeated at the start of the next line.
          if (repeatHyphen && bare && !bareBreaks) {
            pen.postWidth = hyphenW;
            pen.postChars = 1;
          }
          if (breakPoint.restShift !== undefined) pen.postShift = breakPoint.restShift;
          items.push(pen);
        }

        prevCharIndex = charIndex;
        prevWidth = breakPoint.widthBefore;
      }

      // Final fragment after last break point
      const finalBox: KPBox = {
        type: 'box',
        width: token.width - prevWidth,
        sourceIndex: t,
        meta: { bold, italic, originalTokenIndex: t, subStart: prevCharIndex, subEnd: textLen },
        chars: hasChip || atomic ? 0 : (stackedChars ?? graphemeCount(tokenText.slice(prevCharIndex, textLen))),
      };
      if (hasChip) finalBox.noTracking = true;
      if (emitText) finalBox.text = isFootnote ? '' : tokenText.slice(prevCharIndex);
      items.push(finalBox);
    } else {
      // Simple text token without break points (an Arabic word has none:
      // it may stretch by its kashidas instead, `KPBox.stretch`).
      const box: KPBox = {
        type: 'box',
        width: token.width,
        sourceIndex: t,
        meta: { bold, italic, originalTokenIndex: t, subStart: 0, subEnd: textLen },
        chars: hasChip || atomic ? 0 : (stackedChars ?? graphemeCount(tokenText)),
      };
      if (hasChip) box.noTracking = true;
      if (emitText) box.text = isFootnote ? '' : tokenText;
      if (token.kashida) box.stretch = token.kashida;
      items.push(box);
    }

    // A closed dash that ends this run, the next run touching it: the line
    // may end on the dash, as after one inside a word.
    if (token.dashJoin) {
      items.push({ type: 'penalty', width: 0, penalty: 0, flagged: false, sourceIndex: t, meta: { bold, italic, originalTokenIndex: t, free: true } });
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
        const spaceSeg: VDTLineSegment = {
          kind: 'space',
          text: token.text,
          width: it.width,
        };
        if (token.captionLabel) spaceSeg.captionLabel = true;
        // A space inside a reference label (#702) is of the reference.
        if (token.refResourceId !== undefined) {
          spaceSeg.refResourceId = token.refResourceId;
          if (token.refAnchor) spaceSeg.refAnchor = true;
          if (token.refPageIndex !== undefined) spaceSeg.refPageIndex = token.refPageIndex;
          spaceSeg.refContinues = true;
        }
        if (token.labelTab) spaceSeg.labelTab = true;
        if (token.charStyle) spaceSeg.charStyle = token.charStyle;
        if (token.charTracking !== undefined) spaceSeg.tracking = token.charTracking;
        lineSegments.push(spaceSeg);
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
    let contentWidth = 0;
    for (let k = 0; k < segments.length; k++) contentWidth += segments[k]!.width;

    // The line's word spacing: as painted, and as the breaker bounds it.
    const lineObj: VDTLine = {
      text: lineText,
      bbox: createBoundingBox(lineIndent, li * lineHeightPx, contentWidth, lineHeightPx),
      baseline: li * lineHeightPx + baselineOffsetPx,
      hyphenated,
      segments,
      isLastLine,
    };
    // The line ends on a hyphen the word carries (EF-140).
    if (hyphenated && breakMeta?.bare) lineObj.hardHyphen = true;
    if (opensRepeated) lineObj.repeatedHyphen = true;
    if (textAlign === 'justify' && !isLastLine) {
      const spaceRatios = justifiedSpaceRatios(segments, lineMaxWidth, normalSpaceWidth);
      if (spaceRatios.justifiedSpaceRatio !== undefined) lineObj.justifiedSpaceRatio = spaceRatios.justifiedSpaceRatio;
      if (spaceRatios.justifiedSpaceLimitRatio !== undefined) lineObj.justifiedSpaceLimitRatio = spaceRatios.justifiedSpaceLimitRatio;
    }
    if (tracking !== 0) lineObj.letterSpacing = tracking;
    lines.push(lineObj);

    lineStart = breakAt + 1;
  }

  return lines;
}
