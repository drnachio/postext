// Content warnings of conditions and variables (#1960): what the Markdown's
// conditions name that the config does not declare, content no variant
// shows, and references into content this version leaves out.

import type { ResolvedConditionsConfig } from '../types/structure/conditions.js';
import { applyConditions, type ConditionIssue } from './apply.js';

/** What a `condition` content warning reports. */
export type ConditionWarningProblem = ConditionIssue['problem'] | 'refToExcluded';

export interface ConditionWarning {
  kind: 'condition';
  problem: ConditionWarningProblem;
  axis?: string;
  value?: string;
  name?: string;
  text?: string;
  sourceStart: number;
  sourceEnd: number;
}

const NO_CONDITIONS = { axes: {}, values: { output: 'pdf' }, variables: {} };

/** Ids a text defines: `{#id}`, `id="…"`, `:anchor{…}`, note definitions. */
const DEFINES_RE = /\{[^{}\n]*?#([\p{L}\p{N}_][\p{L}\p{N}_.:-]*)|\bid\s*=\s*["']?([\p{L}\p{N}_][\p{L}\p{N}_.:-]*)|^\s*\[\^([^\]\s]+)\]:/gmu;
/** References a text makes: `:ref{…}`, pandoc-crossref `@fig:x`, LaTeX
 *  `\ref{x}`, links to `#id`, note calls `[^id]`. */
const REFS_RE = /:ref\{[^}]*?(?:id\s*=\s*["']?|#|\{)([\p{L}\p{N}_][\p{L}\p{N}_.:-]*)|(?<![\p{L}\p{N}_\\])@((?:[Ss]ec|[Ff]ig|[Tt]bl|[Ee]q|[Ll]st):[\p{L}\p{N}_](?:[\p{L}\p{N}_.:-]*[\p{L}\p{N}_])?)|\\(?:eq)?ref\{([^{}\s]+)\}|\]\(#([^)\s]+)\)|\[\^([^\]\s]+)\](?!:)/gu;
/** `:ref[fig-x]` and `:ref{fig-x}` with a bare id. */
const BARE_REF_RE = /:ref(?:\[\s*#?([\p{L}\p{N}_][\p{L}\p{N}_.:-]*)\s*\]|\{\s*([\p{L}\p{N}_][\p{L}\p{N}_.:-]*)\s*\})/gu;

function idsIn(text: string): Set<string> {
  const out = new Set<string>();
  for (const m of text.matchAll(DEFINES_RE)) out.add((m[1] ?? m[2] ?? `^${m[3]}`)!);
  return out;
}

/**
 * The `condition` warnings of one document's Markdown body; `offset` is
 * where the body begins in the document (after its front matter).
 */
export function conditionWarnings(body: string, conditions: ResolvedConditionsConfig | undefined, offset = 0): ConditionWarning[] {
  const applied = applyConditions(body, conditions ?? NO_CONDITIONS);
  if (!applied) return [];
  const out: ConditionWarning[] = [];
  const seen = new Set<string>();
  for (const issue of applied.issues) {
    const key = `${issue.problem}|${issue.axis ?? ''}|${issue.value ?? ''}|${issue.name ?? ''}|${issue.sourceStart}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({ kind: 'condition', ...issue, sourceStart: issue.sourceStart + offset, sourceEnd: issue.sourceEnd + offset });
  }
  if (applied.excluded.length > 0) {
    const left = new Set<string>();
    for (const r of applied.excluded) for (const id of idsIn(body.slice(r.start, r.end))) left.add(id);
    const kept = idsIn(applied.text);
    const report = (id: string, at: number, length: number): void => {
      if (!left.has(id) || kept.has(id)) return;
      const start = applied.toOriginal(at);
      out.push({ kind: 'condition', problem: 'refToExcluded', name: id.replace(/^\^/, ''), sourceStart: start + offset, sourceEnd: start + length + offset });
    };
    for (const m of applied.text.matchAll(REFS_RE)) {
      const id = m[1] ?? m[2] ?? m[3] ?? m[4] ?? (m[5] !== undefined ? `^${m[5]}` : undefined);
      if (id) report(id, m.index!, m[0].length);
    }
    for (const m of applied.text.matchAll(BARE_REF_RE)) report((m[1] ?? m[2])!, m.index!, m[0].length);
  }
  return out;
}

/** The warning in words. */
export function conditionWarningText(w: Omit<ConditionWarning, 'sourceStart' | 'sourceEnd'>): string {
  const cond = w.text !== undefined ? ` in "${w.text}"` : '';
  switch (w.problem) {
    case 'unknownAxis':
      return `The condition${cond} names the axis "${w.axis}", which conditions.axes does not declare, so it is false — declare the axis or correct its name`;
    case 'unknownValue':
      return `The condition${cond} names the value "${w.value}"${w.axis ? ` of "${w.axis}"` : ''}, which no axis declares, so it never holds — add it to the axis's values or correct it`;
    case 'neverShown':
      return `No declared variant shows the content under the condition${cond}: it is left out of every version — check the condition or the variants`;
    case 'strayOtherwise':
      return 'This :::otherwise does not follow a :::when (or another :::otherwise), so it is left out — put it right after the :::when it completes';
    case 'variableUndefined':
      return `The variable "${w.name}" is not declared in variables, so "[${w.name}]" prints — declare it or correct its name`;
    case 'variableNoValue':
      return `The variable "${w.name}" has no value for this version, so "[${w.name}]" prints — add one, or a $default`;
    case 'unknownVariant':
      return `conditions.active names the variant "${w.name}", which conditions.variants does not declare — the axes keep their defaults`;
    case 'refToExcluded':
      return `This refers to "${w.name}", which this version leaves out, so the reference has nothing to point to — make the reference conditional too, or keep its target`;
  }
}
