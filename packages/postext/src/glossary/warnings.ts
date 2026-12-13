// Content warnings of a glossary (#1961).

import type { GlossaryCarry, ResolvedGlossaryConfig } from '../types/structure/glossary.js';
import { applyConditions } from '../conditions/apply.js';
import type { ResolvedConditionsConfig } from '../types/structure/conditions.js';
import { DEFAULT_GLOSSARY_CONFIG } from '../defaults/structure/glossary.js';
import { entriesOfMarkdown, mergeEntries, type TermsIssue } from './entries.js';
import { applyGlossaryUses, hasGlossaryUses } from './uses.js';
import { unmarkedUses } from './unmarked.js';

/** `undefinedTerm`: a use names no entry (its id prints); `duplicateId`:
 *  an id defined twice (the first definition counts); `unreadable`: a
 *  `:::terms` body that is not YAML; `noId`: a listed entry without `id`;
 *  `seeUnknown`: `see` or `seeAlso` names no entry. */
export type GlossaryWarningProblem = 'undefinedTerm' | 'duplicateId' | 'unreadable' | 'noId' | 'seeUnknown';

export interface GlossaryWarning {
  kind: 'glossary';
  problem: GlossaryWarningProblem;
  id?: string;
  target?: string;
  message?: string;
  sourceStart?: number;
  sourceEnd?: number;
}

/** An entry's words written out in plain text (#1991, see the
 *  `glossaryUnmarkedUse` content warning). */
export interface GlossaryUnmarkedWarning {
  kind: 'glossaryUnmarkedUse';
  id: string;
  text: string;
  sourceStart: number;
  sourceEnd: number;
}

const NO_CONDITIONS = { axes: {}, values: { output: 'pdf' }, variables: {} };
const TERMS_PROBLEM: Record<TermsIssue['problem'], GlossaryWarningProblem> = { unreadable: 'unreadable', duplicate: 'duplicateId', noId: 'noId' };

/** The warnings of a document's `:::terms` blocks and uses. `offset`:
 *  where the body begins in the document. */
export function glossaryWarnings(body: string, conditions: ResolvedConditionsConfig | undefined, glossary: ResolvedGlossaryConfig | undefined, carry: GlossaryCarry | undefined, offset = 0): (GlossaryWarning | GlossaryUnmarkedWarning)[] {
  const out: (GlossaryWarning | GlossaryUnmarkedWarning)[] = [];
  if (glossary?.checks?.unmarkedUse) out.push(...unmarkedWarnings(body, conditions, carry, offset));
  if (body.includes('terms')) {
    const issues: TermsIssue[] = [];
    const own = entriesOfMarkdown(body, issues);
    const before = new Set((carry?.entries ?? []).map((e) => e.id));
    for (const issue of issues) {
      out.push({ kind: 'glossary', problem: TERMS_PROBLEM[issue.problem], ...(issue.id ? { id: issue.id } : {}), ...(issue.message ? { message: issue.message } : {}), sourceStart: issue.sourceStart + offset, sourceEnd: issue.sourceEnd + offset });
    }
    // An id another chapter defined first (the host's seed holds every
    // chapter's, this one's included: only a different definition counts).
    for (const e of own) {
      const earlier = carry?.entries?.find((c) => c.id === e.id);
      if (before.has(e.id) && earlier && JSON.stringify(earlier) !== JSON.stringify(e)) out.push({ kind: 'glossary', problem: 'duplicateId', id: e.id });
    }
  }
  if (!hasGlossaryUses(body)) return out;
  const applied = applyConditions(body, conditions ?? NO_CONDITIONS);
  const text = applied?.text ?? body;
  const uses = applyGlossaryUses(text, { config: glossary ?? DEFAULT_GLOSSARY_CONFIG, ...(carry ? { carry } : {}) });
  for (const issue of uses?.issues ?? []) {
    const start = applied ? applied.toOriginal(issue.sourceStart) : issue.sourceStart;
    const end = applied ? applied.toOriginal(issue.sourceEnd) : issue.sourceEnd;
    out.push({ kind: 'glossary', problem: 'undefinedTerm', id: issue.id, sourceStart: start + offset, sourceEnd: end + offset });
  }
  return out;
}

/** The places the text writes an entry's words out (#1991), in the text
 *  this version prints. */
function unmarkedWarnings(body: string, conditions: ResolvedConditionsConfig | undefined, carry: GlossaryCarry | undefined, offset: number): GlossaryUnmarkedWarning[] {
  const entries = mergeEntries(carry?.entries, body.includes('terms') ? entriesOfMarkdown(body) : []);
  if (entries.length === 0) return [];
  const applied = applyConditions(body, conditions ?? NO_CONDITIONS);
  const text = applied?.text ?? body;
  const at = (n: number): number => (applied ? applied.toOriginal(n) : n) + offset;
  return unmarkedUses(text, entries).map((u) => ({ kind: 'glossaryUnmarkedUse', id: u.id, text: u.text, sourceStart: at(u.sourceStart), sourceEnd: at(u.sourceEnd) }));
}

/** A definition the margin had no room for (#1989, see the
 *  `glossaryMarginUnplaced` content warning). */
export interface GlossaryMarginWarning {
  kind: 'glossaryMarginUnplaced';
  id: string;
  reason: 'narrow' | 'long' | 'full' | 'vertical';
  handling: 'footnote' | 'dropped';
}

const MARGIN_REASON: Record<GlossaryMarginWarning['reason'], string> = {
  narrow: 'the margin is narrower than four of the note\'s ems',
  long: 'it runs past glossary.margin.maxLines',
  full: 'the notes above it and the foot of the page leave it no room',
  vertical: 'margin notes are set beside horizontal text only',
};

export function glossaryWarningText(w: Omit<GlossaryWarning, 'kind'> | GlossaryMarginWarning | Pick<GlossaryUnmarkedWarning, 'kind' | 'id' | 'text'>): string {
  if ('kind' in w && w.kind === 'glossaryUnmarkedUse') {
    return `"${w.text}" is written out where the glossary entry "${w.id}" could be cited: it reads no first use and adds no page to the list. Write :gls{${w.id}}, or set check: false on the entry`;
  }
  if ('reason' in w) {
    return `The definition of "${w.id}" does not go in the margin: ${MARGIN_REASON[w.reason]}. ${w.handling === 'footnote' ? 'It is set as a footnote of the use' : 'It is left out (glossary.margin.fallback: none)'}`;
  }
  switch (w.problem) {
    case 'undefinedTerm': return `The glossary use ":gls{${w.id}}" names no entry: its id prints as written. Define "${w.id}" in a :::terms block of the book, or correct the id`;
    case 'duplicateId': return `The glossary entry "${w.id}" is defined twice: the first definition counts. Give one of them another id`;
    case 'unreadable': return `A :::terms block could not be read (${w.message ?? 'not YAML'}): its entries are left out. Write one entry per id, as "id:" followed by its indented fields`;
    case 'noId': return 'An entry of a :::terms list has no "id": it is left out. Give it an id, or write the entries as a map keyed by id';
    case 'seeUnknown': return `The glossary entry "${w.id}" sends the reader to "${w.target}", which no entry defines: the reference is left out`;
  }
}
