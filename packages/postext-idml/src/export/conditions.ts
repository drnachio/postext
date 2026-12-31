// A book's versions as InDesign's conditional text, and its variables as
// text variables (#1985). Laid out with every version's text
// (`conditions.review: 'plain'`), the book says where each condition holds
// (`applyConditions`): each value of a declared axis becomes a condition
// (`Audience: Teacher`) in the axis's colour, a condition that names more
// than one axis a condition of its own (shown in the versions where it
// holds); the text carries them as `AppliedConditions`, the text the
// active version leaves out stands hidden, and each declared variant is a
// condition set. InDesign shows text while any of its conditions is shown,
// which is a choice among an axis's values: a condition on two axes, or
// one nested in another, is the one condition its whole test makes.
// `:var{name}` prints a text variable of InDesign (custom text) that holds
// the value; a variable that follows an axis (`$by`) is set as text, since
// a text variable holds one value whatever the condition set.

import { applyConditions, conditionAxes, evaluateCondition, reviewAxisColor } from 'postext';
import type { ConditionsConfig, ConditionTerm, DisplayLine, DisplayRun } from 'postext';
import type { VDTDocument } from 'postext/writer';
import { attr, escapeAttr } from '../xml/write.js';
import type { Writer } from './writer.js';

type Resolved = NonNullable<VDTDocument['config']['conditions']>;
type Values = Record<string, string>;

/** What a range of text carries: its conditions (the `AppliedConditions`
 *  value) and whether the active version hides it. One object per set of
 *  conditions, so runs compare them by identity. */
export interface CondMark {
  applied: string;
  hidden: boolean;
}

// The ID is escaped once for Self. A space-separated list of references
// escapes that ID again (see native IDML decision 550).
const identifier = (name: string): string => name.replace(/%/g, '%25').replace(/:/g, '%3a');

interface ConditionDef {
  self: string;
  name: string;
  /** Shown in a version with these values. */
  shows: (values: Values) => boolean;
  color: string;
  label: [string, string][];
}

interface Segment {
  start: number;
  end: number;
  mark?: CondMark;
}

interface DocPlan {
  segments: Segment[];
  /** Each printed variable by the offset of its `:var{…}`. */
  variables: Map<number, string>;
}

/** The label keys a condition carries for the importer to read back. */
export const LABEL_AXIS = 'postext:axis';
export const LABEL_VALUE = 'postext:value';
export const LABEL_WHEN = 'postext:when';

export class ConditionPlan {
  private readonly docs = new Map<VDTDocument, DocPlan>();
  /** The conditions by name, and by what they test. */
  private readonly conditions = new Map<string, ConditionDef>();
  private readonly byKey = new Map<string, ConditionDef>();
  private readonly marks = new Map<string, CondMark>();
  /** Text variables used, by name: their value as printed. */
  readonly variables = new Map<string, string>();
  /** Variables printed that follow an axis (`$by`): set as text. */
  readonly followAxis = new Set<string>();
  private readonly active: Values;

  constructor(
    private readonly rc: Resolved,
    docs: readonly VDTDocument[],
    sources: readonly (string | undefined)[],
    /** Mark conditional text (the layout holds every version's). */
    private readonly marking: boolean,
  ) {
    this.active = rc.values;
    // Every value of every axis is a condition, used or not: the designer
    // sees the axes whole, and an import reads them back whole.
    if (marking) for (const [axis, a] of Object.entries(rc.axes)) for (const v of a.values) this.valueCondition(axis, v);
    docs.forEach((doc, i) => {
      const md = sources[i];
      if (md === undefined) return;
      const result = applyConditions(md, doc.config.conditions ?? rc);
      if (!result) return;
      const variables = new Map<number, string>();
      for (const use of result.variableUses) {
        if (rc.variablesByAxis?.[use.name]) this.followAxis.add(use.name);
        else if (rc.variables[use.name] !== undefined) variables.set(use.start, use.name);
      }
      const segments: Segment[] = [];
      for (const r of marking ? result.conditional ?? [] : []) {
        const mark = this.markOf(r.when);
        paint(segments, { start: r.start, end: r.end, ...(mark ? { mark } : {}) });
      }
      this.docs.set(doc, { segments, variables });
    });
  }

  /** Whether the plan has anything to say. */
  get empty(): boolean {
    return [...this.docs.values()].every((d) => d.segments.length === 0 && d.variables.size === 0);
  }

  /** The marks of a run of a line: its pieces, each with its conditions
   *  and the variable it prints. `text` is what the export writes of the
   *  run (a chip's words padded): a run whose text is its own is cut where
   *  its conditions change, any other takes its first character's. */
  pieces(doc: VDTDocument, line: DisplayLine, run: DisplayRun, text: string, carried: boolean): { text: string; mark?: CondMark; variable?: string }[] {
    const plan = carried ? undefined : this.docs.get(doc);
    if (!plan || !text) return [{ text }];
    const at = (i: number) => line.map[run.textStart + i] ?? -1;
    if (text !== run.text) {
      let first = -1;
      for (let i = 0; i < run.text.length && first < 0; i++) first = at(i);
      const mark = first >= 0 ? markAt(plan.segments, first) : undefined;
      return [{ text, ...(mark ? { mark } : {}) }];
    }
    const out: { text: string; mark?: CondMark; variable?: string }[] = [];
    let mark: CondMark | undefined;
    for (let i = 0; i < text.length; i++) {
      const off = at(i);
      if (off >= 0) mark = markAt(plan.segments, off);
      const variable = off >= 0 ? plan.variables.get(off) : undefined;
      const last = out[out.length - 1];
      if (last && last.mark === mark && last.variable === variable) last.text += text[i];
      else out.push({ text: text[i]!, ...(mark ? { mark } : {}), ...(variable ? { variable } : {}) });
    }
    // A variable is written as one only where its whole value stands in
    // the piece (not cut by a line, a run or a style).
    let k = 0;
    return out.map((p) => {
      const from = k;
      k += p.text.length;
      if (!p.variable) return p;
      const off = plan.variables.has(at(from)) ? at(from) : -1;
      const whole = line.map[run.textStart + from - 1] !== off && line.map[run.textStart + k] !== off && p.text === plainValue(this.rc.variables[p.variable] ?? '');
      if (whole) return p;
      const { variable: _v, ...rest } = p;
      void _v;
      return rest;
    });
  }

  /** A text variable's instance, its value as printed. */
  variableXml(w: Writer, name: string, text: string): string {
    if (!this.variables.has(name)) this.variables.set(name, text);
    return `<TextVariableInstance${attr('Self', w.next())}${attr('Name', name)}${attr('ResultText', text)}${attr('AssociatedTextVariable', variableSelf(name))}/>`;
  }

  /** The mark of text shown under every one of `terms`. */
  private markOf(terms: ConditionTerm[]): CondMark | undefined {
    const axes = this.rc.axes;
    const holds = (values: Values) => terms.every((t) => evaluateCondition(t.expr, { axes, values }));
    const named = [...new Set(terms.flatMap((t) => [...conditionAxes(t.expr, this.rc)]))].filter((a) => a in axes);
    if (named.length === 0) return undefined;
    let defs: ConditionDef[] | undefined;
    if (named.length === 1) {
      const axis = named[0]!;
      const values = axes[axis]!.values.filter((v) => holds({ ...this.active, [axis]: v }));
      if (values.length === axes[axis]!.values.length) return undefined;
      if (values.length > 0) defs = values.map((v) => this.valueCondition(axis, v));
    }
    defs ??= [this.compound(terms, holds, named[0]!)];
    const applied = defs.map((d) => d.self.replace(/%/g, '%25').replace(/ /g, '%20')).join(' ');
    let mark = this.marks.get(applied);
    if (!mark) this.marks.set(applied, (mark = { applied, hidden: !defs.some((d) => d.shows(this.active)) }));
    return mark;
  }

  private add(name: string, make: (self: string, name: string) => ConditionDef, key: string): ConditionDef {
    const known = this.byKey.get(key);
    if (known) return known;
    let unique = name;
    for (let n = 2; this.conditions.has(unique); n++) unique = `${name} (${n})`;
    const def = make(`Condition/${identifier(unique)}`, unique);
    this.conditions.set(unique, def);
    this.byKey.set(key, def);
    return def;
  }

  private valueCondition(axis: string, value: string): ConditionDef {
    const a = this.rc.axes[axis]!;
    const name = `${a.label || axis}: ${a.labels?.[value] || value}`;
    return this.add(name, (self, n) => ({ self, name: n, shows: (values) => values[axis] === value, color: reviewAxisColor(axis, this.rc.axes), label: [[LABEL_AXIS, axis], [LABEL_VALUE, value]] }), `${axis}=${value}`);
  }

  private compound(terms: ConditionTerm[], holds: (values: Values) => boolean, axis: string): ConditionDef {
    const when = terms.length === 1 ? terms[0]!.source : terms.map((t) => `(${t.source})`).join(' and ');
    return this.add(when, (self, n) => ({ self, name: n, shows: holds, color: reviewAxisColor(axis, this.rc.axes), label: [[LABEL_WHEN, when]] }), `when:${when}`);
  }

  /** The values of each declared variant: its own over the axes'
   *  defaults, `output` and `locale` as this run's. */
  private variantValues(): [string, Values][] {
    const defaults: Values = {};
    for (const [name, a] of Object.entries(this.rc.axes)) {
      const v = a.default !== undefined && a.values.includes(a.default) ? a.default : a.values[0];
      if (v !== undefined) defaults[name] = v;
    }
    const builtIn: Values = {};
    for (const k of ['output', 'locale']) if (this.active[k] !== undefined) builtIn[k] = this.active[k]!;
    return Object.entries(this.rc.variants).map(([name, v]) => [name, { ...defaults, ...v, ...builtIn }]);
  }

  /** The design map's text variables, conditions, condition sets and
   *  the conditional-text preference. */
  designMapXml(): string {
    let xml = '';
    for (const [name, value] of this.variables) {
      xml += `<TextVariable${attr('Self', variableSelf(name))}${attr('Name', name)} VariableType="CustomTextType"><CustomTextVariablePreference${attr('Contents', value)}/></TextVariable>`;
    }
    const defs = [...this.conditions.values()];
    if (!defs.length) return xml;
    for (const d of defs) {
      const label = d.label.map(([k, v]) => `<KeyValuePair${attr('Key', k)}${attr('Value', v)}/>`).join('');
      xml += `<Condition${attr('Self', d.self)}${attr('Name', d.name)} IndicatorMethod="UseHighlight" UnderlineIndicatorAppearance="Wavy"${attr('Visible', d.shows(this.active))}><Properties>${colorXml(d.color)}${label ? `<Label>${label}</Label>` : ''}</Properties></Condition>`;
    }
    let activeSet = 'n';
    for (const [name, values] of this.variantValues()) {
      const self = `ConditionSet/${identifier(name)}`;
      if (name === this.rc.variant) activeSet = self;
      const pairs = defs.map((d) => `<ListItem type="list"><ListItem type="object">${escapeAttr(d.self)}</ListItem><ListItem type="boolean">${d.shows(values)}</ListItem></ListItem>`).join('');
      xml += `<ConditionSet${attr('Self', self)}${attr('Name', name)}><Properties><SetConditions type="list">${pairs}</SetConditions></Properties></ConditionSet>`;
    }
    xml += `<ConditionalTextPreference ShowConditionIndicators="ShowIndicators"${attr('ActiveConditionSet', activeSet)}/>`;
    return xml;
  }
}

export const variableSelf = (name: string): string => `dTextVariablen${name}`;

/** A variable's Markdown value as its words print. */
function plainValue(markdown: string): string {
  return markdown.replace(/\\(.)/g, '$1').replace(/[*_`~]+/g, '').replace(/\s+/g, ' ').trim();
}

/** An indicator colour as InDesign's RGB list (0–255). */
function colorXml(hex: string): string {
  const h = hex.replace('#', '');
  const full = h.length === 3 ? h.split('').map((c) => c + c).join('') : h.slice(0, 6);
  const rgb = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) || 0);
  return `<IndicatorColor type="list">${rgb.map((v) => `<ListItem type="double">${v}</ListItem>`).join('')}</IndicatorColor>`;
}

/** Paint `s` over the disjoint segments: the ranges come outer first, so
 *  an inner range (a phrase in a block) takes its part of the outer one. */
function paint(segments: Segment[], s: Segment): void {
  if (s.end <= s.start) return;
  const out: Segment[] = [];
  for (const g of segments) {
    if (g.end <= s.start || g.start >= s.end) {
      out.push(g);
      continue;
    }
    if (g.start < s.start) out.push({ ...g, end: s.start });
    if (g.end > s.end) out.push({ ...g, start: s.end });
  }
  out.push(s);
  out.sort((a, b) => a.start - b.start);
  segments.length = 0;
  segments.push(...out);
}

function markAt(segments: Segment[], offset: number): CondMark | undefined {
  let lo = 0;
  let hi = segments.length - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const g = segments[mid]!;
    if (offset < g.start) hi = mid - 1;
    else if (offset >= g.end) lo = mid + 1;
    else return g.mark;
  }
  return undefined;
}

/** The plan of a package: when the documents carry their Markdown
 *  (`IdmlOptions.sources`) and declare conditions or variables. Text is
 *  marked when the book was laid out with every version's text. */
export function conditionPlan(docs: readonly VDTDocument[], sources: readonly (string | undefined)[] | undefined): ConditionPlan | undefined {
  const rc = docs[0]?.config.conditions;
  if (!sources || !rc) return undefined;
  const plan = new ConditionPlan(rc, docs, sources, rc.review === 'plain');
  return plan.empty ? undefined : plan;
}

/** The conditions a group of runs shares: `mark` when every run has the
 *  same, `any` when some run has some. */
export function commonMark(runs: readonly { cond?: CondMark; text: string; object?: string }[]): { mark?: CondMark; any: boolean } {
  const set = runs.filter((r) => r.text || r.object);
  const any = set.some((r) => r.cond);
  const first = set[0]?.cond;
  return first && set.every((r) => r.cond === first) ? { mark: first, any } : { any };
}

/** The config to lay a book out with for its IDML package: with
 *  `conditions: 'all'` (the default) a book that declares axes is laid out
 *  with every version's text (`conditions.review: 'plain'`), which the
 *  package marks as conditional text; `'active'` lays out the active
 *  version only, as the PDF prints it. A book reviewed with its marks
 *  (`review: true`) is laid out so. */
export function idmlLayoutConfig<T extends { conditions?: ConditionsConfig }>(config: T, conditions: 'all' | 'active' = 'all'): T {
  const c = config.conditions;
  if (conditions !== 'all' || !c?.axes || Object.keys(c.axes).length === 0 || c.review === true) return config;
  return { ...config, conditions: { ...c, review: 'plain' } };
}
