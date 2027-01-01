// Bind the public CSS shorthands and scoped language settings to one
// paragraph command. The worker keeps its own caches across requests.
import { dictionaryInForce } from '../hyphenation/dictionary.js';
import { configureLanguage } from '../hyphenation/sessionRules.js';
import type { InlineSpan } from '../parse/index.js';
import { paragraphSession } from './nativeDesk.js';
import type { ParagraphFace, ParagraphRequest } from '../session/paragraph.js';
import { getSlashBreaks } from '../measure/breakRules.js';
import { getMeasureLanguage } from '../measure/canvas/state.js';
import { getCjkLineBreak } from '../measure/cjk/cjkClasses.js';
import { getCjkComposition } from '../measure/cjk/cjkPunctuation/composition.js';
import { canvasFont, withPxSize } from '../measure/fontString.js';
import { getMeasureDirection } from '../measure/rtl/bidiLines.js';
import { getMeasureScriptContext } from '../measure/script.js';
import { getMeasureRegion, getMeasureUprightDigits, getMeasureWritingMode } from '../measure/vertical.js';
import {
  type MeasureBlockOptions, type MeasuredBlock, lineInsetsAt, lineMeasure, lineStartAt,
  markInsetLines, uniformMeasureFrom,
} from '../measure/types.js';

// These are immutable CSS requests. Resolution to installed faces is
// deliberately left to the current session, even on a shorthand cache hit.
const fonts = new Map<string, ParagraphFace>();
function shorthand(css: string): ParagraphFace {
  const hit = fonts.get(css);
  if (hit) return hit;
  const parsed = canvasFont(css);
  if (!parsed) throw new Error(`postext: expected a pixel size and family in "${css}"`);
  const { families, px, request } = parsed;
  const face = { families, px, weight: request.weight, italic: request.style === 'italic' };
  if (fonts.size === 64) fonts.clear();
  fonts.set(css, face);
  return face;
}

function requestFont(css: readonly string[]): ParagraphRequest['font'] {
  const normal = shorthand(css[0]!);
  if (css.length === 1) return { ...normal, boldWeight: normal.weight };
  const boldWeight = shorthand(css[1]!).weight;
  const variant = (slot: number) => {
    const face = shorthand(css[slot]!);
    return face.px === normal.px && face.weight === (slot & 1 ? boldWeight : normal.weight)
      && face.italic === (slot & 2 ? !normal.italic : normal.italic)
      && face.families.length === normal.families.length && face.families.every((name, i) => name === normal.families[i])
      ? null : face;
  };
  const variants = [variant(1), variant(2), variant(3)] as const;
  return variants.some(Boolean) ? { ...normal, boldWeight, variants } : { ...normal, boldWeight };
}

/** Preserve CSS spelling, including quoted names and fallbacks. Only a
 *  face selected from the caller's own list reuses its shorthand. */
function restoreFace(run: { fontString?: string }, original: string): void {
  if (!run.fontString || run.fontString === original) return;
  const face = canvasFont(run.fontString);
  const requested = canvasFont(original)?.request;
  if (face && requested && face.request.family === requested.family
    && face.request.weight === requested.weight && face.request.style === requested.style) {
    run.fontString = withPxSize(original, () => face.px);
  }
}

function requestedFamily(css: readonly string[], run: { bold?: boolean; italic?: boolean }): string {
  return css[(run.bold ? 1 : 0) | (run.italic ? 2 : 0)] ?? css[0]!;
}

export function measure(
  input: { text: string } | { spans: readonly InlineSpan[] }, css: readonly string[],
  width: number, lineHeight: number, options?: MeasureBlockOptions,
): MeasuredBlock {
  const widths: number[] = [];
  const indents: number[] = [];
  const { restWidths, lineIndentsPx, lineInsets } = options ?? {};
  const length = 'text' in input ? input.text.length : input.spans.reduce((n, span) => n + span.text.length, 0);
  const last = Math.min(length, uniformMeasureFrom(restWidths, lineIndentsPx, lineInsets));
  for (let i = 0; i <= last; i++) {
    widths.push(lineMeasure(width, restWidths, i) - (lineInsets ? lineInsetsAt(lineInsets, i).end : 0));
    indents.push(lineStartAt(options, i));
  }
  const session = paragraphSession();
  configureLanguage(session);
  const language = getMeasureLanguage();
  const result = session.measureParagraph({
    ...input, widths, indents, lineHeight, bundledFallbacks: true,
    font: requestFont(css),
    ...(language ? { language } : {}), hostShaping: !language, dictionary: dictionaryInForce(),
    slashBreaks: getSlashBreaks(), scriptContext: getMeasureScriptContext().enabled,
    region: getMeasureRegion(), uprightDigits: getMeasureUprightDigits(),
    options: {
      ...options, direction: options?.direction ?? getMeasureDirection(),
      writingMode: options?.writingMode ?? getMeasureWritingMode(),
      cjkLineBreak: options?.cjkLineBreak ?? getCjkLineBreak(),
      cjkComposition: options?.cjkComposition ?? getCjkComposition(),
    },
  });
  // A scaled face reuses the caller's CSS shorthand (including quotes,
  // family fallbacks and numeric weights). Keep an actual fallback face.
  for (const line of result.lines) for (const part of line.segments ?? []) {
    if (part.fontString) restoreFace(part, requestedFamily(css, part));
    if (part.chip) for (const run of part.chip.runs) restoreFace(run, requestedFamily(css, run));
    if (part.swatch?.icon) restoreFace(part.swatch.icon, css[0]!);
    if (part.sideMarker) for (const run of part.sideMarker.runs) restoreFace(run, requestedFamily(css, part));
    const note = part.ruby ?? part.warichu;
    if (note) for (const run of note.runs) {
      // A face without these characters falls back to the base text.
      restoreFace(run, requestedFamily(css, part));
      restoreFace(run, note.fontString);
    }
  }
  markInsetLines(result.lines, width, options);
  return result;
}
