// Edits of a book's versions (#1960), pure: the axes it varies on, the
// named variants and the active version (`conditions`), shared by the
// Conditions section and the version switcher over the previews.

import type { ConditionAxisConfig, ConditionsConfig, ConditionValues, PostextConfig } from 'postext';

/** What the active version is: the axes' defaults, a declared variant, or
 *  values picked by axis. */
export type ActiveChoice = { kind: 'defaults' } | { kind: 'variant'; name: string } | { kind: 'custom'; values: ConditionValues };

export function activeChoice(conditions: ConditionsConfig | undefined): ActiveChoice {
  const active = conditions?.active;
  if (typeof active === 'string' && active.trim() !== '') return { kind: 'variant', name: active };
  if (active && typeof active === 'object' && Object.keys(active).length > 0) return { kind: 'custom', values: active };
  return { kind: 'defaults' };
}

/** `conditions` as stored: empty parts dropped, and never an `output` (a
 *  run sets it: each preview and export its own). `undefined` when nothing
 *  is left. */
export function cleanConditions(conditions: ConditionsConfig): ConditionsConfig | undefined {
  const next: ConditionsConfig = { ...conditions };
  delete next.output;
  if (next.axes && Object.keys(next.axes).length === 0) delete next.axes;
  if (next.variants && Object.keys(next.variants).length === 0) delete next.variants;
  if (next.active === '' || (typeof next.active === 'object' && Object.keys(next.active).length === 0)) delete next.active;
  return Object.keys(next).length > 0 ? next : undefined;
}

/** The config patch that stores `conditions`. */
export function conditionsPatch(conditions: ConditionsConfig): Partial<PostextConfig> {
  return { conditions: cleanConditions(conditions) };
}

/** Free text as a list of values: split at commas, trimmed, without
 *  repeats or blanks. */
export function parseValues(text: string): string[] {
  const out: string[] = [];
  for (const part of text.split(',')) {
    const v = part.trim();
    if (v.length > 0 && !out.includes(v)) out.push(v);
  }
  return out;
}

/** A name the Markdown can write in a condition (`audience`, `eu-north`). */
export function axisName(raw: string): string {
  return raw.trim().replace(/[^\p{L}\p{N}_-]+/gu, '-').replace(/^-+|-+$/g, '');
}

export function nextName(prefix: string, taken: Iterable<string>): string {
  const set = new Set(taken);
  let n = set.size + 1;
  while (set.has(`${prefix}${n}`)) n++;
  return `${prefix}${n}`;
}

const renameKey = <T>(record: Record<string, T>, from: string, to: string): Record<string, T> =>
  Object.fromEntries(Object.entries(record).map(([k, v]) => [k === from ? to : k, v]));

const withoutKey = <T>(record: Record<string, T>, key: string): Record<string, T> =>
  Object.fromEntries(Object.entries(record).filter(([k]) => k !== key));

/** An axis renamed in the axes, the variants and the active values. */
export function renameAxis(conditions: ConditionsConfig, from: string, to: string): ConditionsConfig {
  const next: ConditionsConfig = { ...conditions, axes: renameKey(conditions.axes ?? {}, from, to) };
  if (conditions.variants) {
    next.variants = Object.fromEntries(Object.entries(conditions.variants).map(([name, values]) => [name, renameKey(values, from, to)]));
  }
  if (conditions.active && typeof conditions.active === 'object') next.active = renameKey(conditions.active, from, to);
  return next;
}

/** An axis removed from the axes, the variants and the active values. */
export function removeAxis(conditions: ConditionsConfig, name: string): ConditionsConfig {
  const next: ConditionsConfig = { ...conditions, axes: withoutKey(conditions.axes ?? {}, name) };
  if (conditions.variants) {
    next.variants = Object.fromEntries(Object.entries(conditions.variants).map(([v, values]) => [v, withoutKey(values, name)]));
  }
  if (conditions.active && typeof conditions.active === 'object') next.active = withoutKey(conditions.active, name);
  return next;
}

/** A variant renamed, and the active version with it when it named it. */
export function renameVariant(conditions: ConditionsConfig, from: string, to: string): ConditionsConfig {
  const next: ConditionsConfig = { ...conditions, variants: renameKey(conditions.variants ?? {}, from, to) };
  if (conditions.active === from) next.active = to;
  return next;
}

/** A variant removed; an active version that named it goes back to the
 *  axes' defaults. */
export function removeVariant(conditions: ConditionsConfig, name: string): ConditionsConfig {
  const next: ConditionsConfig = { ...conditions, variants: withoutKey(conditions.variants ?? {}, name) };
  if (conditions.active === name) delete next.active;
  return next;
}

/** One value of a values-by-axis record set, or left to the default
 *  (`undefined`). */
export function setAxisValue(values: ConditionValues, axis: string, value: string | undefined): ConditionValues {
  const next = { ...values };
  if (value === undefined) delete next[axis];
  else next[axis] = value;
  return next;
}

/** The axis's own values, its default checked against them. */
export function axisDefault(axis: ConditionAxisConfig): string | undefined {
  return axis.default !== undefined && axis.values.includes(axis.default) ? axis.default : axis.values[0];
}

/** A value's label: the axis's own, else the value. */
export function valueLabel(axis: ConditionAxisConfig | undefined, value: string): string {
  return axis?.labels?.[value] || value;
}

/** The review of every version (#1983) turned on or off: `review` is kept
 *  only when on. */
export function setReview(conditions: ConditionsConfig, on: boolean): ConditionsConfig {
  const next: ConditionsConfig = { ...conditions };
  if (on) next.review = true;
  else delete next.review;
  return next;
}
