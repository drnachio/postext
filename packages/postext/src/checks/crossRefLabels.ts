// Cross-references whose words disagree with what they point at (#2414): a
// link written by hand, `[Figure 4.2](#fig-map)` or `:ref{id="fig-map"
// text="Figure 4.2"}`, whose target the book numbers 4.1, or which names a
// table where it points at a figure. A `:ref` that prints its own label
// can never be wrong; the words a person typed can, after an edit moves a
// figure or a backlist migration renumbers them. EPUBCheck only sees that
// the target id exists.

import { contentOutline, continuationAfter } from '../pipeline/index.js';
import { extractFrontmatter } from '../parse/frontmatter.js';
import { resolveCrossRefsConfig } from '../defaults/structure/crossRefs.js';
import { effectiveResourceTypes } from '../defaults/resources/resourceTypes.js';
import type { LayoutContinuation, OutlineEntry, PostextConfig, Resource } from '../types.js';

/** What a cross-reference can point at, with the number the book prints
 *  for it. */
export interface CrossRefTarget {
  id: string;
  kind: 'heading' | 'anchor' | 'resource';
  /** The bare number (`4.2`, `3`). */
  number: string;
  /** What a default `:ref` prints: `Figure 4.2`, `Theorem 2`, `(3)`; for
   *  a heading, its number. */
  label: string;
  /** A resource's type id and caption prefix (`figure`, `Figure`). */
  typeId?: string;
  prefix?: string;
  /** The book's chapter (0-based) it is in. */
  chapter: number;
  /** Words that name it, lower case: a heading's `crossRefs` label words
   *  (`chapter`, `section`), a statement's (`theorem`). */
  words?: string[];
}

/** A cross-reference whose words name another number or kind of target
 *  than the one it links to. */
export interface CrossRefLabelIssue {
  /** `numberMismatch`: the words give another number (`Figure 4.2` for
   *  figure 4.1); `typeMismatch`: they name another kind of target
   *  (`Table 3` for a figure). */
  kind: 'numberMismatch' | 'typeMismatch';
  /** The chapter (index in the list given) the reference is written in. */
  chapter: number;
  /** Offsets of the reference in that chapter's Markdown as given (front
   *  matter included). */
  sourceStart: number;
  sourceEnd: number;
  /** The target's id. */
  id: string;
  /** The label the words give (`Figure 4.2`). */
  written: string;
  /** What the book prints for the target (`Figure 4.1`). */
  expected: string;
}

type Chapter = { markdown: string };

/** The numbered targets of a book by id, and the words that name each
 *  type of resource (its caption prefix, short label and name, lower
 *  case), by type id. */
export interface CrossRefTargets {
  byId: Map<string, CrossRefTarget>;
  typeWords: Map<string, string[]>;
}

/** Every numbered target of the book by id: headings with an `{#id}`,
 *  labelled equations and numbered statements, and numbered resources,
 *  numbered as the layout numbers them (each chapter going on from the
 *  last). The first of a repeated id wins, as links resolve. */
export function bookCrossRefTargets(
  chapters: readonly Chapter[],
  config?: PostextConfig,
  resources?: readonly Resource[],
  start?: LayoutContinuation,
): CrossRefTargets {
  const targets = new Map<string, CrossRefTarget>();
  const add = (t: CrossRefTarget) => { if (!targets.has(t.id)) targets.set(t.id, t); };
  let before = start;
  const given = resources ? [...resources] : undefined;
  const crossRefs = resolveCrossRefsConfig(config?.crossRefs, config?.locale);
  const headingWords = [crossRefs.chapter, crossRefs.section].flatMap(wordsOf);
  chapters.forEach(({ markdown }, chapter) => {
    const content = { markdown, ...(given ? { resources: given } : {}) };
    for (const e of contentOutline(content, config, before).outline) {
      const target = targetOf(e, chapter);
      if (target?.kind === 'heading') target.words = headingWords;
      if (target) add(target);
    }
    before = continuationAfter(content, config, before);
  });
  const typeWords = new Map<string, string[]>();
  for (const t of effectiveResourceTypes(config, resources ?? [])) {
    const words = [t.captionPrefix, t.shortLabel, t.name, t.namePlural ?? ''].map((w) => w.trim().replace(/\.$/, '').toLowerCase()).filter(Boolean);
    typeWords.set(t.id, [...new Set(words)]);
  }
  return { byId: targets, typeWords };
}

/** The words of a label or template, lower case (`chapter {n}` →
 *  `chapter`). */
function wordsOf(text: string): string[] {
  return [...text.matchAll(/\p{L}[\p{L}\p{M}]*/gu)].map((m) => m[0].toLowerCase());
}

function targetOf(e: OutlineEntry, chapter: number): CrossRefTarget | undefined {
  if (e.kind === 'resource' && e.resource && e.number) {
    const prefix = e.resource.prefix.trim();
    return { id: e.resource.id, kind: 'resource', number: e.number, label: prefix ? `${prefix} ${e.number}` : e.number, typeId: e.resource.typeId, prefix, chapter };
  }
  if (!e.anchorId || !e.number) return undefined;
  if (e.kind === 'heading' && e.numbered) return { id: e.anchorId, kind: 'heading', number: e.number, label: e.number, chapter };
  if (e.kind === 'anchor') {
    const label = e.numberLabel ?? e.number;
    return { id: e.anchorId, kind: 'anchor', number: e.number, label, chapter, words: wordsOf(label) };
  }
  return undefined;
}

/** A reference found in the text: where, which target, and the words. */
interface Written {
  start: number;
  end: number;
  id: string;
  /** The link's own words (`[…](#id)`, `text="…"`). */
  text?: string;
  /** The word typed before a reference that prints its number alone
   *  (`Figure :ref{id=x style=number}`, `Table~\ref{x}`). */
  before?: string;
}

/** A label: a word (or `§`) and the number after it. Digits only: a
 *  Roman or lettered number is the book's own style, not compared. */
const LABEL = /(\p{L}[\p{L}\p{M}]*\.?|§)[\s ~]*(\p{Nd}+(?:[.\-‐‑–:]\p{Nd}+)*\p{Ll}?)(?![\p{Nd}\p{L}])/gu;
const WORD_BEFORE = /(\p{L}[\p{L}\p{M}]*\.?)[\s ~]*$/u;

function lastLabel(text: string): { word: string; number: string } | undefined {
  let found: { word: string; number: string } | undefined;
  for (const m of text.matchAll(LABEL)) found = { word: m[1]!, number: m[2]! };
  return found;
}

const normalNumber = (n: string): string => n.replace(/[()\s ]/g, '').replace(/[\-‐‑–:]/g, '.').toLowerCase();
const normalWord = (w: string): string => w.replace(/\.$/, '').toLowerCase();

/** Whether `word` is `prefix` or an abbreviation of it (`Fig.`): two
 *  letters at least, or one of a script without case (`图`). */
const names = (word: string, prefix: string): boolean => {
  const w = normalWord(word);
  return (w.length >= 2 || /\p{Lo}/u.test(w)) && prefix.toLowerCase().startsWith(w);
};

/** The type ids whose words `word` names. */
const typesNamed = (word: string, typeWords: ReadonlyMap<string, string[]>): string[] =>
  [...typeWords].filter(([, words]) => words.some((p) => names(word, p))).map(([id]) => id);

/** Whether the word before a number labels it (`Figure 4`, `§ 2`,
 *  `section 3`, `图4`), rather than being a word of the sentence (`in 3
 *  cases`). */
function isLabelWord(word: string, target: CrossRefTarget, named: readonly string[]): boolean {
  if (word === '§' || /^[\p{Lu}\p{Lt}\p{Lo}]/u.test(word)) return true;
  if (named.length > 0) return true;
  return (target.words ?? []).includes(normalWord(word));
}

/** The parts of a chapter that are text: its body past the front matter,
 *  with fenced code and inline code blanked (offsets kept). */
function scannable(markdown: string, frontMatter: boolean): string {
  const skip = frontMatter ? extractFrontmatter(markdown).contentOffset : 0;
  const blank = (t: string) => t.replace(/[^\n]/g, ' ');
  const lines = (blank(markdown.slice(0, skip)) + markdown.slice(skip)).split('\n');
  let fence: string | undefined;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const mark = /^\s{0,3}(`{3,}|~{3,})/.exec(line)?.[1];
    if (fence) {
      if (mark && mark[0] === fence[0] && mark.length >= fence.length && line.trim() === mark) fence = undefined;
      lines[i] = blank(line);
    } else if (mark) {
      fence = mark;
      lines[i] = blank(line);
    }
  }
  return lines.join('\n').replace(/(`+)[^`\n][^\n]*?\1/g, blank);
}

function attr(attrs: string, name: string): string | undefined {
  const m = new RegExp(`(?:^|\\s)${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s}]+))`).exec(attrs);
  return m ? (m[1] ?? m[2] ?? m[3]) : undefined;
}

/** The references of a chapter whose words can be compared. */
function writtenRefs(text: string): Written[] {
  const out: Written[] = [];
  // Markdown links to an anchor of the book (not pictures).
  for (const m of text.matchAll(/(?<!!)\[((?:[^[\]\\\n]|\\.){1,200})\]\(\s*#([^)\s"']+)(?:\s+"[^"\n]*")?\s*\)/g)) {
    let id = m[2]!;
    try { id = decodeURIComponent(id); } catch { /* as written */ }
    out.push({ start: m.index!, end: m.index! + m[0].length, id, text: m[1]!.replace(/\\(.)/g, '$1') });
  }
  // `:ref{…}`: its `text`, or the word before a bare number.
  for (const m of text.matchAll(/:ref\{([^}\n]{1,400})\}/g)) {
    const attrs = m[1]!;
    const id = attr(attrs, 'id');
    if (!id) continue;
    const own = attr(attrs, 'text');
    const at = m.index!;
    if (own !== undefined) out.push({ start: at, end: at + m[0].length, id, text: own });
    else if (attr(attrs, 'style') === 'number') {
      const before = WORD_BEFORE.exec(text.slice(Math.max(0, at - 40), at))?.[1];
      if (before) out.push({ start: at, end: at + m[0].length, id, before });
    }
  }
  // LaTeX `\ref{x}` prints the number alone.
  for (const m of text.matchAll(/\\ref\{([^}\s]{1,200})\}/g)) {
    const at = m.index!;
    const before = WORD_BEFORE.exec(text.slice(Math.max(0, at - 40), at))?.[1];
    if (before) out.push({ start: at, end: at + m[0].length, id: m[1]!, before });
  }
  return out.sort((a, b) => a.start - b.start);
}

/** The target an id names: as written, or without a pandoc-crossref
 *  prefix (`fig:map` → `map`), or with one. */
function lookup(targets: ReadonlyMap<string, CrossRefTarget>, id: string): CrossRefTarget | undefined {
  return targets.get(id) ?? targets.get(id.replace(/^(?:sec|fig|tbl|eq|lst):/, ''));
}

/**
 * The cross-references of `chapters` whose words disagree with their
 * target (#2414): the number they give is not the one the book prints, or
 * the word names another type of resource (`Table` for a figure). Only
 * words a person wrote are read (a link's text, a `:ref`'s `text`, the
 * word typed before a reference that prints its number alone); targets
 * without a number in digits are left alone. `frontMatter`: the
 * chapters whose Markdown opens with front matter to skip (the book's
 * first, by default).
 */
export function crossRefLabelIssues(
  chapters: readonly Chapter[],
  { byId: targets, typeWords }: CrossRefTargets,
  options: { frontMatter?: (index: number) => boolean } = {},
): CrossRefLabelIssue[] {
  const issues: CrossRefLabelIssue[] = [];
  chapters.forEach(({ markdown }, chapter) => {
    const text = scannable(markdown, options.frontMatter ? options.frontMatter(chapter) : chapter === 0);
    for (const ref of writtenRefs(text)) {
      const target = lookup(targets, ref.id);
      if (!target || !/\p{Nd}/u.test(target.number)) continue;
      const label = ref.text !== undefined ? lastLabel(ref.text) : ref.before ? { word: ref.before, number: '' } : undefined;
      const named = label ? typesNamed(label.word, typeWords) : [];
      if (!label || !isLabelWord(label.word, target, named)) continue;
      const at = { chapter, sourceStart: ref.start, sourceEnd: ref.end, id: ref.id };
      const written = label.number ? `${label.word} ${label.number}` : label.word;
      // The word names a type of resource the target is not.
      if (named.length > 0 && !(target.typeId && named.includes(target.typeId))) {
        issues.push({ kind: 'typeMismatch', ...at, written, expected: target.label });
        continue;
      }
      if (label.number && normalNumber(label.number) !== normalNumber(target.number)) {
        issues.push({ kind: 'numberMismatch', ...at, written, expected: target.label });
      }
    }
  });
  return issues;
}
