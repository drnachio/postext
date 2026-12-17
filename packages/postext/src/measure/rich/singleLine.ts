// Fast path for single-line paragraphs on the Knuth–Plass optimal path (#2228):
// when all tokens fit on line 0 with looseness === 0 and no fixed breaks or
// runt conflict, build the exact single VDTLine and break trace directly
// without allocating KPItem[] or running the DP solver.
import type { VDTLine, VDTLineSegment } from '../../vdt.js';
import { createBoundingBox } from '../../vdt.js';
import { cleanSoftHyphens } from '../../knuthPlass/utils.js';
import { trimChipLineEdges } from '../chipEdges.js';
import { pieceScriptContext } from '../script.js';
import type { MeasureBlockOptions } from '../types.js';
import type { RichToken } from './tokens.js';

interface KpHooks {
  __postextKpTap?: unknown;
  __postextKpImpl?: unknown;
}

/** Whether a research hook is attached that must observe every KP call. */
export function hasKpHooks(): boolean {
  const hooks = globalThis as KpHooks;
  return hooks.__postextKpTap !== undefined || hooks.__postextKpImpl !== undefined;
}

function buildBoxSegment(
  token: RichToken,
  subStart: number,
  subEnd: number,
  width: number,
): VDTLineSegment & { smallCaps?: boolean } {
  const subText = subStart === 0 && subEnd === token.text.length ? token.text : token.text.slice(subStart, subEnd);
  const cleanText = cleanSoftHyphens(subText);
  const pieceScript = token.scriptContext
    ?? (token.wordScript !== undefined
      ? pieceScriptContext(token.text, subStart, subEnd, token.wordScript)
      : undefined);
  const segment: VDTLineSegment & { smallCaps?: boolean } = {
    kind: token.mathRender ? 'math' : token.swatch ? 'swatch' : token.chip ? 'chip' : 'text',
    text: cleanText,
    width,
    bold: token.bold || undefined,
    italic: token.italic || undefined,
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
  return segment;
}

/**
 * Try to lay out `tokens` as a single line identical to Knuth–Plass.
 * Returns `null` when the paragraph may take more than one line or requires
 * the full DP solver (looseness, fixed breaks, runt threshold, hooks).
 */
export function trySingleLineRich(
  tokens: readonly RichToken[],
  available: number,
  lineIndent: number,
  lineHeightPx: number,
  baselineOffsetPx: number,
  runtPenalty: number,
  runtMinWidth: number,
  options: MeasureBlockOptions,
): { lines: VDTLine[]; breaks: number[] } | null {
  if (hasKpHooks()) return null;
  if ((options.looseness ?? 0) !== 0 || options.keepBreaks?.path === 'rich') return null;

  let totalWidth = 0;
  let itemCount = 0;
  for (let t = 0; t < tokens.length; t++) {
    const token = tokens[t]!;
    totalWidth += token.width;
    if (token.kind === 'space') {
      itemCount++;
    } else {
      let bpCount = 0;
      const bps = token.breakPoints;
      if (bps) {
        for (let b = 0; b < bps.length; b++) {
          if (!bps[b]!.greedyOnly) bpCount++;
        }
      }
      itemCount += bpCount * 2 + 1;
      if (token.dashJoin) itemCount++;
    }
  }
  if (totalWidth > available - 1e-6) return null;
  if (runtPenalty > 0 && totalWidth > 0 && totalWidth < runtMinWidth) return null;

  const lineSegments: (VDTLineSegment & { smallCaps?: boolean })[] = [];
  const textParts: string[] = [];
  for (let t = 0; t < tokens.length; t++) {
    const token = tokens[t]!;
    if (token.kind === 'space') {
      const seg: VDTLineSegment = { kind: 'space', text: token.text, width: token.width };
      if (token.captionLabel) seg.captionLabel = true;
      if (token.refResourceId !== undefined) {
        seg.refResourceId = token.refResourceId;
        if (token.refAnchor) seg.refAnchor = true;
        if (token.refPageIndex !== undefined) seg.refPageIndex = token.refPageIndex;
        seg.refContinues = true;
      }
      if (token.labelTab) seg.labelTab = true;
      if (token.charStyle) seg.charStyle = token.charStyle;
      if (token.charTracking !== undefined) seg.tracking = token.charTracking;
      lineSegments.push(seg);
      textParts.push(token.text);
      continue;
    }
    const bps = token.breakPoints;
    let hasBp = false;
    if (bps) {
      for (let b = 0; b < bps.length; b++) {
        if (!bps[b]!.greedyOnly) { hasBp = true; break; }
      }
    }
    if (hasBp && bps) {
      let prevCharIndex = 0;
      let prevWidth = 0;
      for (let b = 0; b < bps.length; b++) {
        const bp = bps[b]!;
        if (bp.greedyOnly) continue;
        const seg = buildBoxSegment(token, prevCharIndex, bp.charIndex, bp.widthBefore - prevWidth);
        lineSegments.push(seg);
        textParts.push(seg.text);
        prevCharIndex = bp.charIndex;
        prevWidth = bp.widthBefore;
      }
      const tail = buildBoxSegment(token, prevCharIndex, token.text.length, token.width - prevWidth);
      lineSegments.push(tail);
      textParts.push(tail.text);
    } else {
      const seg = buildBoxSegment(token, 0, token.text.length, token.width);
      lineSegments.push(seg);
      textParts.push(seg.text);
    }
  }

  while (lineSegments.length > 0 && lineSegments[lineSegments.length - 1]!.kind === 'space') {
    lineSegments.pop();
    textParts.pop();
  }

  const lineText = textParts.join('');
  const segments = trimChipLineEdges(lineSegments);
  let contentWidth = 0;
  for (let i = 0; i < segments.length; i++) contentWidth += segments[i]!.width;
  if (contentWidth > available + 1e-6) return null;

  const line: VDTLine = {
    text: lineText,
    bbox: createBoundingBox(lineIndent, 0, contentWidth, lineHeightPx),
    baseline: baselineOffsetPx,
    hyphenated: false,
    segments,
    isLastLine: true,
  };
  return { lines: [line], breaks: [itemCount + 1] };
}
