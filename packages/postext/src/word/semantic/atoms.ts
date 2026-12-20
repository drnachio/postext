// Inline constructs Word cannot hold as such (#1390): their source extent
// (the parser records only where a placeholder starts) and the text the
// Word file shows for them.

import type { InlineSpan } from '../../parse/types.js';
import type { WriterContext } from './context.js';
import type { OutlineEntry } from '../../types.js';
import { anchorRefLabel, anchorTargetsOf, findAnchorTarget, resourceRefId, type AnchorTarget, type AnchorTargets } from '../../pipeline/references/crossRefs.js';
import { outlineLookup, resolveMathRefs } from '../../pipeline/text/statementNumbering.js';
import { resourceRefLabel } from './engineNumbers.js';
import { bookOutline } from './fields.js';
import { wordBookmarkName } from './wml.js';

/** Index just past a balanced `open … close` group starting at `i`
 *  (backslash escapes and quoted strings inside braces skipped), or `i`
 *  when there is none. */
function balanced(md: string, i: number, open: string, close: string, limit: number): number {
  if (md[i] !== open) return i;
  let depth = 0;
  let quote = '';
  for (let k = i; k < limit; k++) {
    const c = md[k];
    if (c === '\\') {
      k++;
      continue;
    }
    if (quote) {
      if (c === quote) quote = '';
      continue;
    }
    if (open === '{' && (c === '"' || c === "'")) quote = c;
    else if (c === open) depth++;
    else if (c === close && --depth === 0) return k + 1;
    else if (c === '\n' && md[k + 1] === '\n') break;
  }
  return i;
}

/**
 * The end of the inline markup that starts at `start` (`:ref{…}`,
 * `:chip[…]{…}`, `\ref{…}`, `[@key, p. 3]`, `[^id]`, `[[…]]{…}`, `@key`),
 * at most `limit` (the source offset of the next mapped character).
 */
export function atomEnd(md: string, start: number, limit: number): number {
  const lim = Math.min(md.length, limit > start ? limit : md.length);
  let i = start;
  const c = md[start];
  if (c === ':') {
    const m = /^:[A-Za-z][\w-]*/.exec(md.slice(start, lim));
    if (m) {
      i = start + m[0].length;
      i = balanced(md, i, '[', ']', lim);
      i = balanced(md, i, '{', '}', lim);
    }
  } else if (c === '\\') {
    const m = /^\\[A-Za-z]+\*?/.exec(md.slice(start, lim));
    if (m) i = balanced(md, start + m[0].length, '{', '}', lim);
  } else if (c === '[') {
    i = balanced(md, start, '[', ']', lim);
    i = balanced(md, i, '{', '}', lim);
  } else if (c === '@') {
    const m = /^@[\w:./-]*[\w]/.exec(md.slice(start, lim));
    if (m) i = start + m[0].length;
  }
  if (i <= start) i = Math.min(lim, start + 1);
  return Math.min(i, lim);
}

const targetsOf = new WeakMap<readonly OutlineEntry[], AnchorTargets>();

function bookTargets(ctx: WriterContext): AnchorTargets {
  const outline = bookOutline(ctx);
  let targets = targetsOf.get(outline);
  if (!targets) targetsOf.set(outline, (targets = anchorTargetsOf(outline)));
  return targets;
}

/** Resolve from the edition before converting a single equation. */
export function equationText(ctx: WriterContext, tex: string): string {
  if (!tex.includes('ref')) return tex;
  const lookup = outlineLookup(bookTargets(ctx));
  return lookup ? resolveMathRefs(tex, lookup) : tex;
}

/** The anchor a reference names (a heading's `{#id}`, an anchor set in
 *  the text), from the book's outline, as the engine finds it: with or
 *  without a pandoc-crossref prefix. */
export function anchorTarget(ctx: WriterContext, id: string): AnchorTarget | undefined {
  return findAnchorTarget(bookTargets(ctx), id);
}

/** The text a `:ref` shows and the bookmark it links to: its own
 *  `text=`, else the resource's label and number, else the anchor's label
 *  as the engine prints it ("chapter 2", "section 4.1", the title, per
 *  the reference's style and `crossRefs`), linked to the anchor's
 *  bookmark (#1444); the id itself only when it names nothing. */
export function refLabel(ctx: WriterContext, ref: NonNullable<InlineSpan['ref']>): RefText {
  const res = ref.anchor ? undefined : ctx.resources.get(resourceRefId(ref.resourceId, (id) => ctx.resources.has(id)));
  if (res) {
    ctx.usedResources.add(res.id);
    return { text: ref.text || resourceRefLabel({ ...ref, resourceId: res.id }, ctx.numbers, [res], ctx.resolved) };
  }
  // A numbered comic strip is no resource, but the engine counts it in its
  // type, and a `:ref` to it prints its label and number ("Fig. 10.1").
  if (!ref.anchor && ctx.numbers.resources[ref.resourceId]?.typeId !== undefined) return { text: ref.text || resourceRefLabel(ref, ctx.numbers, [], ctx.resolved) };
  const target = anchorTarget(ctx, ref.resourceId);
  if (!target) return { text: ref.text || ref.resourceId };
  const bookmark = wordBookmarkName(target.id);
  if (!bookmark) return { text: anchorRefLabel(ref, target, ctx.resolved.crossRefs).text };
  // A label that prints the target's page: the page is the Word layout's,
  // a PAGEREF to the bookmark (the engine's own page would be wrong in
  // Word, and before layout it is only a "?").
  const label = anchorRefLabel(ref, { ...target, pageLabel: PAGE_SLOT }, ctx.resolved.crossRefs).text;
  const at = label.indexOf(PAGE_SLOT);
  if (at >= 0) return { text: label.slice(0, at) + label.slice(at + 1), bookmark, page: { before: label.slice(0, at), after: label.slice(at + 1) } };
  return { text: label, bookmark };
}

/** What a reference shows: its text, the bookmark it links to, and, for a
 *  label that prints a page, the words around the page number. */
export interface RefText {
  text: string;
  bookmark?: string;
  page?: { before: string; after: string };
}

/** Stands for the page number while the label is built (a private-use
 *  character no case rule changes). */
const PAGE_SLOT = '\uE000';

/** The text a chip shows: its words. */
export function chipText(chip: NonNullable<InlineSpan['chip']>): string {
  return chip.spans.map((s) => s.text).join('').replace(/\u2028/g, ' ');
}
