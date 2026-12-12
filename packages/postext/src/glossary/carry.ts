// What a chapter hands the next about its glossary (#1961): the entries
// read so far and the entries whose first use it read.

import { applyConditions } from '../conditions/apply.js';
import type { ResolvedConfig } from '../vdt.js';
import type { GlossaryCarry } from '../types/structure/glossary.js';
import { DEFAULT_GLOSSARY_CONFIG } from '../defaults/structure/glossary.js';
import { entriesOfMarkdown, mergeEntries } from './entries.js';
import { applyGlossaryUses, hasGlossaryUses } from './uses.js';

const NO_CONDITIONS = { axes: {}, values: { output: 'pdf' }, variables: {} };

/** The carry after `body` (a chapter's Markdown, front matter aside),
 *  undefined when there is nothing to carry. */
export function glossaryCarryAfter(body: string, resolved: ResolvedConfig, before?: GlossaryCarry): GlossaryCarry | undefined {
  const own = body.includes('terms') ? entriesOfMarkdown(body) : [];
  const entries = mergeEntries(before?.entries, own);
  const config = resolved.glossary ?? DEFAULT_GLOSSARY_CONFIG;
  let used = before?.used ?? [];
  if (config.firstUse.scope === 'book' && hasGlossaryUses(body)) {
    const text = applyConditions(body, resolved.conditions ?? NO_CONDITIONS)?.text ?? body;
    const read = applyGlossaryUses(text, { config, carry: { entries, used } });
    if (read && read.firstUsed.length > 0) used = [...used, ...read.firstUsed];
  }
  if (entries.length === 0 && used.length === 0) return undefined;
  return { ...(entries.length > 0 ? { entries } : {}), ...(used.length > 0 ? { used } : {}) };
}

/** The entries of every chapter of a book, for the first chapter's
 *  continuation: a use may come before the `:::terms` that defines it. */
export function bookGlossarySeed(markdowns: readonly string[]): GlossaryCarry | undefined {
  let entries: ReturnType<typeof entriesOfMarkdown> = [];
  for (const markdown of markdowns) {
    if (markdown.includes('terms')) entries = mergeEntries(entries, entriesOfMarkdown(markdown));
  }
  return entries.length > 0 ? { entries } : undefined;
}
