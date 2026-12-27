// The format of a run: read off a segment, compared and written as
// elements and classes.

import type { VDTLineSegment } from 'postext';
import type { Format } from '../model.js';
import { idOf, xmlAttr } from './text.js';
import type { InlineContext } from './context.js';

/**
 * The classes beyond `pt-dots` that emphasis marks need (#428), '' for the
 * filled dot on the writing mode's default side (under horizontal text,
 * right of vertical text: the `.pt-dots` rule, Chinese practice). The
 * shape and fill: `pt-dots-<fill>-<shape>` (`pt-dots-filled-sesame`, the
 * Japanese 傍点). The side, in the flow frame as the layout gives it:
 * `pt-dots-over` (over horizontal text, right of vertical text) in a
 * horizontal document, `pt-dots-under` (under, left) in a vertical one.
 */
export function dotsClasses(dots: NonNullable<NonNullable<VDTLineSegment['cjkMarks']>['dots']>, vertical: boolean): string {
  const out: string[] = [];
  if (dots.style !== 'dot' || dots.fill !== 'filled') out.push(`pt-dots-${dots.fill}-${dots.style}`);
  if (dots.position !== (vertical ? 'over' : 'under')) out.push(`pt-dots-${dots.position}`);
  return out.join(' ');
}

export function formatOf(seg: { bold?: boolean; italic?: boolean }, full?: VDTLineSegment, ctx?: InlineContext): Format {
  const fmt: Format = {};
  if (seg.bold) fmt.bold = true;
  if (seg.italic) fmt.italic = true;
  if (!full) return fmt;
  if (full.lang !== undefined && full.lang !== ctx?.lang) fmt.lang = full.lang;
  if (full.script) fmt.script = full.script;
  if (full.fontString?.includes('small-caps')) fmt.smallCaps = true;
  if (full.captionLabel) fmt.label = true;
  if (full.cjkMarks?.dots) {
    fmt.dots = true;
    const classes = dotsClasses(full.cjkMarks.dots, ctx?.vertical === true);
    if (classes) {
      fmt.dotsStyle = classes;
      for (const cls of classes.split(' ')) ctx?.dotsClass?.(cls);
    }
  }
  if (full.cjkMarks?.properName !== undefined) fmt.proper = full.cjkMarks.properName;
  if (full.cjkMarks?.bookTitle !== undefined) fmt.book = full.cjkMarks.bookTitle;
  if (full.cjkMarks?.sideline) fmt.side = { style: full.cjkMarks.sideline.style, position: full.cjkMarks.sideline.position };
  if (full.charStyle) fmt.charStyle = full.charStyle.style;
  if (full.mark) fmt.mark = { style: full.mark.style, id: full.mark.id };
  if (full.gloss) fmt.gloss = { role: full.gloss.role, n: full.gloss.n, ...(full.gloss.expansion !== undefined ? { expansion: full.gloss.expansion } : {}) };
  if (full.tcy) fmt.tcy = true;
  if (full.orientation) fmt.orientation = full.orientation;
  if (full.warichu) fmt.warichu = true;
  // A marker in the line gap, or one the layout moved to the right of a
  // vertical line (reduced, shifted, on the line: no superscript).
  if (full.sideMarker) fmt.note = 'side';
  else if (full.footnoteId !== undefined && full.baselineShift !== undefined && !full.script) fmt.note = 'right';
  return fmt;
}

/** `inner` inside the elements and classes of `fmt`. */
export function wrapFormat(inner: string, fmt: Format): string {
  let cls = '';
  if (fmt.smallCaps) cls += ' pt-sc';
  if (fmt.label) cls += ' pt-label';
  if (fmt.dots) cls += fmt.dotsStyle ? ` pt-dots ${fmt.dotsStyle}` : ' pt-dots';
  if (fmt.proper !== undefined && fmt.proper !== false) cls += ' pt-proper';
  if (fmt.book !== undefined && fmt.book !== false) cls += ' pt-book';
  if (fmt.side) cls += ` pt-side${fmt.side.position === 'over' ? ' pt-side-over' : ''}${fmt.side.style !== 'solid' ? ` pt-side-${fmt.side.style}` : ''}`;
  if (fmt.tcy) cls += ' pt-tcy';
  if (fmt.orientation) cls += ` pt-${fmt.orientation}`;
  if (fmt.warichu) cls += ' pt-warichu';
  if (fmt.done) cls += ' pt-done';
  if (fmt.charStyle !== undefined) cls += ` ${idOf('pt-cs-', fmt.charStyle)}`;
  let out = cls ? `<span class="${cls.slice(1)}">${inner}</span>` : inner;
  // A marker in the line gap: a box of no advance from which it runs back
  // over the character it marks (see `.pt-note-side`).
  if (fmt.note === 'side') out = `<span class="pt-note-side"><span>${out}</span></span>`;
  else if (fmt.note === 'right') out = `<span class="pt-note-right">${out}</span>`;
  if (fmt.script) out = `<${fmt.script}>${out}</${fmt.script}>`;
  if (fmt.strike) out = `<s>${out}</s>`;
  if (fmt.underline) out = `<u>${out}</u>`;
  if (fmt.italic) out = `<em>${out}</em>`;
  if (fmt.bold) out = `<strong>${out}</strong>`;
  if (fmt.mark) out = `<mark class="${fmt.mark.style ? `pt-mk ${idOf('pt-mk-', fmt.mark.style)}` : 'pt-mk'}">${out}</mark>`;
  if (fmt.gloss) out = fmt.gloss.role === 'abbr' && fmt.gloss.expansion !== undefined ? `<abbr title="${xmlAttr(fmt.gloss.expansion)}">${out}</abbr>` : `<dfn>${out}</dfn>`;
  if (fmt.lang) out = `<span lang="${xmlAttr(fmt.lang)}" xml:lang="${xmlAttr(fmt.lang)}">${out}</span>`;
  return out;
}

export function formatKey(fmt: Format): string {
  return `${fmt.bold ? 'b' : ''}|${fmt.italic ? 'i' : ''}|${fmt.script ?? ''}|${fmt.smallCaps ? 'c' : ''}|${fmt.label ? 'l' : ''}|${fmt.dots ? `d${fmt.dotsStyle ?? ''}` : ''}|${fmt.proper !== undefined && fmt.proper !== false ? `p${typeof fmt.proper === 'number' ? fmt.proper : ''}` : ''}|${fmt.book !== undefined && fmt.book !== false ? `k${typeof fmt.book === 'number' ? fmt.book : ''}` : ''}|${fmt.side ? `s${fmt.side.style}${fmt.side.position}` : ''}|${fmt.tcy ? 't' : ''}|${fmt.orientation ?? ''}|${fmt.warichu ? 'w' : ''}|${fmt.done ? 'x' : ''}|${fmt.lang ?? ''}|${fmt.strike ? 's' : ''}|${fmt.underline ? 'u' : ''}|${fmt.charStyle ?? ''}|${fmt.mark ? `m${fmt.mark.id}:${fmt.mark.style}` : ''}|${fmt.gloss ? `g${fmt.gloss.n}` : ''}`;
}

export const EMPTY_FORMAT_KEY = formatKey({});
