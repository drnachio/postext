// InDesign's conditional text as the book's versions (#1985): each
// condition becomes a test of an axis, the text it holds `:when[…]{…}` (a
// paragraph all of whose text holds it, a `:::when` around the paragraph),
// each condition set a variant, and each custom text variable a variable
// of the book that `:var{name}` prints.
//
// A condition a Postext export wrote names its axis and value in its
// label (`postext:axis`, `postext:value`) or the test it stands for
// (`postext:when`), so the book comes back with its own axes. Any other
// condition is an axis of its own with two values, `shown` and `hidden`:
// text under several conditions is shown while any of them is, which is
// what the `or` of their tests says.

import type { ConditionAxisConfig, ConditionsConfig, VariablesConfig } from 'postext';
import type { IdmlCondition, IdmlDocument } from '../../model/document.js';
import { LABEL_AXIS, LABEL_VALUE, LABEL_WHEN } from '../../export/conditions.js';

type Term = { axis: string; value: string } | { when: string };

/** `s` without the hyphens at either end (a scan, not a regular
 *  expression, so a long run of hyphens costs nothing). */
function trimHyphens(s: string): string {
  let a = 0;
  let b = s.length;
  while (a < b && s[a] === '-') a++;
  while (b > a && s[b - 1] === '-') b--;
  return s.slice(a, b);
}

const slug = (name: string, fallback: string): string => trimHyphens(name.normalize('NFKD').replace(/[̀-ͯ]/g, '').toLowerCase().replace(/[^a-z0-9_-]+/g, '-')) || fallback;

/** A condition's name with the `Condition/` of its `Self` taken off. */
const nameOfSelf = (self: string): string => self.replace(/^Condition\//, '');

export class ImportedConditions {
  private readonly terms = new Map<string, Term>();
  private readonly axes = new Map<string, ConditionAxisConfig & { values: string[] }>();
  /** Axes of conditions no Postext export wrote: `shown` / `hidden`. */
  private readonly flags = new Set<string>();
  private readonly taken = new Set<string>();
  /** Custom text variables, by `Self`: the book's name for each. */
  private readonly variableNames = new Map<string, string>();
  readonly variables: Record<string, string> = {};

  constructor(private readonly doc: IdmlDocument) {
    for (const c of doc.conditions.values()) this.read(c);
    const names = new Set<string>();
    for (const [self, v] of doc.textVariables) {
      if (v.type !== 'CustomTextType') continue;
      let name = slug(v.name, 'variable');
      for (let n = 2; names.has(name); n++) name = `${slug(v.name, 'variable')}-${n}`;
      names.add(name);
      this.variableNames.set(self, name);
      this.variables[name] = v.contents ?? '';
    }
  }

  private read(c: IdmlCondition): Term {
    const known = this.terms.get(c.self);
    if (known) return known;
    const label = c.label ?? {};
    let term: Term;
    if (label[LABEL_WHEN]) term = { when: label[LABEL_WHEN] };
    else if (label[LABEL_AXIS] && label[LABEL_VALUE]) {
      const axis = label[LABEL_AXIS];
      const value = label[LABEL_VALUE];
      let a = this.axes.get(axis);
      if (!a) this.axes.set(axis, (a = { values: [] }));
      if (!a.values.includes(value)) a.values.push(value);
      if (c.visible && a.default === undefined) a.default = value;
      // The name an export gave it: `Axis label: value label`.
      const cut = c.name.indexOf(': ');
      if (cut >= 0) {
        const axisLabel = c.name.slice(0, cut);
        const valueLabel = c.name.slice(cut + 2);
        if (axisLabel !== axis) a.label = axisLabel;
        if (valueLabel !== value) (a.labels ??= {})[value] = valueLabel;
      }
      term = { axis, value };
    } else {
      let axis = slug(c.name || nameOfSelf(c.self), 'condition');
      for (let n = 2; this.taken.has(axis) || this.axes.has(axis); n++) axis = `${slug(c.name, 'condition')}-${n}`;
      this.taken.add(axis);
      this.flags.add(axis);
      this.axes.set(axis, { values: ['shown', 'hidden'], label: c.name || nameOfSelf(c.self), default: c.visible ? 'shown' : 'hidden' });
      term = { axis, value: 'shown' };
    }
    this.terms.set(c.self, term);
    return term;
  }

  /** The condition text under `conditions` is shown under (any of them),
   *  or undefined for none. */
  when(conditions: readonly string[]): string | undefined {
    if (!conditions.length) return undefined;
    const byAxis = new Map<string, string[]>();
    const tests: string[] = [];
    for (const self of conditions) {
      const t = this.read(this.doc.conditions.get(self) ?? { self, name: nameOfSelf(self), visible: true });
      if ('when' in t) tests.push(conditions.length > 1 ? `(${t.when})` : t.when);
      else {
        const list = byAxis.get(t.axis) ?? [];
        if (!list.includes(t.value)) list.push(t.value);
        byAxis.set(t.axis, list);
      }
    }
    for (const [axis, values] of byAxis) tests.unshift(values.length === 1 ? `${axis}=${values[0]}` : `${axis}="${values.join(' ')}"`);
    return tests.join(' or ');
  }

  /** The book's name of a text variable it carries. */
  variable(self: string): string | undefined {
    return this.variableNames.get(self);
  }

  /** The book's `conditions` and `variables`. */
  config(): { conditions?: ConditionsConfig; variables?: VariablesConfig } {
    const out: { conditions?: ConditionsConfig; variables?: VariablesConfig } = {};
    if (Object.keys(this.variables).length) out.variables = { ...this.variables };
    if (!this.axes.size) return out;
    const axes: Record<string, ConditionAxisConfig> = {};
    for (const [name, a] of this.axes) {
      const own: ConditionAxisConfig = { values: [...a.values] };
      if (a.default !== undefined && a.default !== a.values[0]) own.default = a.default;
      if (a.label) own.label = a.label;
      if (a.labels) own.labels = { ...a.labels };
      axes[name] = own;
    }
    const conditions: ConditionsConfig = { axes };
    // Each condition set is a variant: the value of each axis it shows.
    const variants: Record<string, Record<string, string>> = {};
    for (const set of this.doc.conditionSets) {
      const values: Record<string, string> = {};
      for (const [self, shown] of set.visibility) {
        const t = this.terms.get(self);
        if (!t || 'when' in t) continue;
        if (this.flags.has(t.axis)) values[t.axis] = shown ? 'shown' : 'hidden';
        else if (shown && values[t.axis] === undefined) values[t.axis] = t.value;
      }
      if (Object.keys(values).length && set.name) variants[set.name] = values;
    }
    if (Object.keys(variants).length) conditions.variants = variants;
    const active = this.doc.conditionSets.find((s) => s.self === this.doc.activeConditionSet);
    if (active && variants[active.name]) conditions.active = active.name;
    out.conditions = conditions;
    return out;
  }
}
