// Review every version at once (#1983): `conditions.review` keeps the text
// each version leaves out, marked. `apply.ts` rewrites the Markdown with
// the marks (a `:::callout` with a side bar around a block, a `:chip` label
// and a `:mark` band around a phrase); this module names their styles and
// makes them from the axes' colours, so the canvas, the PDF, the HTML
// viewer and the EPUB paint them as any other box, chip and mark.

import type { CalloutStyleConfig } from '../types/boxes/callouts.js';
import type { ChipStyleConfig, MarkStyleConfig } from '../types/text/inlineStyles.js';
import type { ColorValue, Dimension } from '../types/page.js';
import type { ConditionAxisConfig } from '../types/structure/conditions.js';
import { conditionAxes, type ConditionExpr, type ConditionScope } from './expression.js';

/** Every review style's id starts with it. */
export const REVIEW_STYLE_PREFIX = 'postext-review-';

/** The colours of the axes that declare none, in turn. */
const PALETTE = ['#2563eb', '#c2410c', '#15803d', '#9333ea', '#be123c', '#0e7490', '#a16207', '#4d7c0f'];
/** The colour of a condition that names no axis anyone declares. */
const OTHER_COLOR = '#6b7280';
/** The ink of what the active version leaves out. */
const LEFT_OUT_INK = '#8a8a8a';
const LEFT_OUT_FILL = '#f1f1f1';
const BUILT_IN_AXES = ['output', 'locale'];
const OTHER = 'other';

/** The axes a review marks, in order: the declared ones, then `output` and
 *  `locale`. */
export function reviewAxisNames(axes: Record<string, ConditionAxisConfig>): string[] {
  return [...Object.keys(axes), ...BUILT_IN_AXES.filter((a) => !(a in axes))];
}

/** An axis's colour in a review: its own `color`, else one of the palette
 *  by its place among the axes. */
export function reviewAxisColor(axis: string | undefined, axes: Record<string, ConditionAxisConfig>): string {
  if (axis === undefined) return OTHER_COLOR;
  const own = axes[axis]?.color;
  if (typeof own === 'string' && /^#[0-9a-f]{3,8}$/i.test(own.trim())) return own.trim();
  const at = reviewAxisNames(axes).indexOf(axis);
  return at < 0 ? OTHER_COLOR : PALETTE[at % PALETTE.length]!;
}

const slug = (axis: string): string => axis.replace(/[^A-Za-z0-9_-]+/g, '_');

/** The style a mark of `axis` takes: `shown` when the active version
 *  prints the content, else the left-out look. */
export function reviewStyleId(axis: string | undefined, shown: boolean): string {
  return `${REVIEW_STYLE_PREFIX}${axis === undefined ? OTHER : `axis-${slug(axis)}`}${shown ? '' : '-out'}`;
}

/** The chip style of a phrase's label. */
export function reviewLabelStyleId(axis: string | undefined, shown: boolean): string {
  return `${reviewStyleId(axis, shown)}-label`;
}

/** The axis whose colour marks a condition: the first it names that the
 *  book declares, else the first it names. */
export function reviewAxisOf(expr: ConditionExpr, scope: ConditionScope): string | undefined {
  const named = [...conditionAxes(expr, scope)];
  return named.find((a) => a in scope.axes) ?? named[0];
}

/** A condition as its label reads: one test with the axis's and the
 *  values' labels (`Audience: Teacher's edition`), anything longer as
 *  written. */
export function reviewLabel(expr: ConditionExpr, source: string, scope: ConditionScope, axes: Record<string, ConditionAxisConfig>): string {
  const written = source.trim().replace(/\s+/g, ' ');
  if (expr.kind !== 'test') return written;
  const axis = expr.axis ?? [...conditionAxes(expr, scope)][0];
  if (axis === undefined) return written;
  const declared = axes[axis];
  const values = expr.values.map((v) => declared?.labels?.[v] || v).join(' / ');
  return `${declared?.label || axis}${expr.negate ? ' ≠ ' : ': '}${values}`;
}

/** A label as a fence's attribute value, quoted. */
export function quoteAttr(text: string): string {
  if (!text.includes('"')) return `"${text}"`;
  if (!text.includes("'")) return `'${text}'`;
  return `"${text.replace(/"/g, '”')}"`;
}

/** A label as the text of a `:chip[…]`. */
export function chipText(text: string): string {
  return text.replace(/[\\[\]]/g, (c) => `\\${c}`);
}

const hex = (value: string): ColorValue => ({ hex: value, model: 'hex' });
const pt = (value: number): Dimension => ({ value, unit: 'pt' });
const em = (value: number): Dimension => ({ value, unit: 'em' });

/** The styles of a review's marks, two of each per axis (shown and left
 *  out) and two for a condition no declared axis takes. */
export function reviewStyles(axes: Record<string, ConditionAxisConfig>): {
  markStyles: MarkStyleConfig[];
  chipStyles: ChipStyleConfig[];
  calloutStyles: CalloutStyleConfig[];
} {
  const markStyles: MarkStyleConfig[] = [];
  const chipStyles: ChipStyleConfig[] = [];
  const calloutStyles: CalloutStyleConfig[] = [];
  for (const axis of [...reviewAxisNames(axes), undefined]) {
    const color = hex(reviewAxisColor(axis, axes));
    for (const shown of [true, false]) {
      const id = reviewStyleId(axis, shown);
      markStyles.push(shown
        ? { id, background: color, opacity: 22, paddingX: em(0.05), line: { position: 'under', style: 'solid', color, thickness: pt(0.6) } }
        : { id, backgroundEnabled: false, color: hex(LEFT_OUT_INK), line: { position: 'through', style: 'solid', color, thickness: pt(0.6) } });
      chipStyles.push({
        id: reviewLabelStyleId(axis, shown),
        ...(shown ? { background: color, color: hex('#ffffff') } : { background: hex('#ffffff'), color }),
        borderColor: color,
        borderWidth: pt(0.5),
        borderRadius: em(0.2),
        paddingX: em(0.25),
        fontSize: em(0.62),
      });
      calloutStyles.push({
        id,
        name: id,
        backgroundEnabled: !shown,
        background: hex(LEFT_OUT_FILL),
        border: { enabled: false },
        stripe: { enabled: true, side: 'start', width: pt(2.5), color },
        padding: { top: pt(2), right: pt(4), bottom: pt(2), left: pt(6) },
        titleStyle: { fontSize: em(0.7), fontWeight: 600, color, gap: pt(2) },
        ...(shown ? {} : { body: { color: hex(LEFT_OUT_INK), boldColor: hex(LEFT_OUT_INK), italicColor: hex(LEFT_OUT_INK) } }),
        marginTop: pt(3),
        marginBottom: pt(3),
        keepTogether: false,
      });
    }
  }
  return { markStyles, chipStyles, calloutStyles };
}

/** One row of a review's legend: an axis, its colour, its values. */
export interface ReviewLegendEntry {
  axis: string;
  label: string;
  color: string;
  values: Array<{ value: string; label: string }>;
}

/** The legend of a review: every declared axis with its colour, the
 *  built-in ones when `extra` names them. */
export function reviewLegend(axes: Record<string, ConditionAxisConfig>, extra: readonly string[] = []): ReviewLegendEntry[] {
  return reviewAxisNames(axes)
    .filter((a) => a in axes || extra.includes(a))
    .map((axis) => {
      const declared = axes[axis];
      return {
        axis,
        label: declared?.label || axis,
        color: reviewAxisColor(axis, axes),
        values: (declared?.values ?? []).map((value) => ({ value, label: declared?.labels?.[value] || value })),
      };
    });
}
