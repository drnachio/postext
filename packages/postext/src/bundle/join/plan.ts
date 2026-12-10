// Chapters of another book joined to this one (#1727): a part of the book
// converted or edited apart (a module of a course, a few chapters laid out
// elsewhere) that belongs in it. Each chapter of the part keeps the number
// the layout gives it, and is added at its place among the book's chapters
// or takes the place of the book's chapter with that number, as the reader
// chooses. The resources its text uses come along; one named as a resource
// the book keeps using is renamed, with every reference to it. The design
// stays the book's: of the part's configuration only the font families the
// book lacks are taken.
//
// Pure: it works on texts and records and says what to change. The Sandbox
// applies the plan to its state, `joinBundleFiles` to a bundle's files.

import type { CustomFontFamily, HeadingCounters, PostextConfig, Resource } from '../../types.js';
import { chapterBody, chapterNumbers, chapterFileNumbers, numberedChapterHeading } from './numbers.js';
import { configPathsNaming, renameResourceInResources, resourceIdRanges, resourcesNamedIn, withResourceRenamed, type ResourceRefFields } from './refs.js';

/** What becomes of one chapter of the part. */
export type PartAction = 'add' | 'replace' | 'skip';

export interface PartChoice {
  action: PartAction;
  /** The chapter's number in the book: where it is added, or which of the
   *  book's chapters it replaces. */
  number: number;
  /** For a chapter with no number (a cover, a prologue, a bibliography),
   *  which no number can place: the book's chapter it replaces, or the one
   *  it is added after (-1: before the first), by position. Left out, such
   *  a chapter is placed by `number` as before. */
  at?: number;
}

/** One side of a join: the book, or the part joined to it. */
export interface JoinSide<R extends ResourceRefFields = Resource> {
  chapters: readonly { title: string; markdown: string }[];
  resources: readonly R[];
  config: PostextConfig;
  /** The bundle's `start.headings`, for one that holds part of a longer book. */
  start?: Partial<HeadingCounters>;
  /** Each chapter's number, for a part gathered from several files, each
   *  counted on its own (null: no number). Left out, the chapters are
   *  counted in a row from `start`. */
  numbers?: readonly (number | null)[];
  /** Where each chapter with no number goes, for a part gathered from
   *  several files, each placed on its own (see {@link partPlaces}; null:
   *  nothing to go by, at the end). Left out, the part's own order says. */
  places?: readonly (PartPlace | null)[];
}

export interface PartChapterInfo {
  /** Its position in the part (from 0). */
  index: number;
  title: string;
  /** The number the layout gives it, or null when it has no numbered
   *  level-1 heading (a cover, a prologue). */
  number: number | null;
  /** The part's resources it uses, its own and the ones they name. */
  resources: string[];
}

export type PartProblem =
  /** A replace with no chapter of that number in the book. */
  | 'noSuchChapter'
  /** Two chapters on one number, or an add on a number the book has. */
  | 'sameNumber'
  /** A number below 1, or not a whole number. */
  | 'badNumber'
  /** A replace by a chapter with no numbered heading: the chapters after
   *  it would lose a number. */
  | 'unnumbered'
  /** Two chapters put in place of the same chapter of the book. */
  | 'samePlace';

/** The resource ids a join can give: the forms every reference reads bare
 *  (`:ref{#id}`, `art=id`). */
const RESOURCE_ID_RE = /^[\p{L}\p{N}_][\p{L}\p{N}_.:-]*$/u;

/** The numbers a side counts its chapters by (null: no number). */
function sideNumbers(side: Pick<JoinSide<ResourceRefFields>, 'chapters' | 'config' | 'start' | 'numbers'>): (number | null)[] {
  return side.numbers ? side.chapters.map((_, i) => side.numbers![i] ?? null) : chapterNumbers(side.chapters, side.config, side.start);
}

/** The numbers the book counts its chapters by (null: no number). */
export function bookNumbers(book: Pick<JoinSide<ResourceRefFields>, 'chapters' | 'config' | 'start' | 'numbers'>): (number | null)[] {
  return sideNumbers(book);
}

/** The ids of the part's resources that `ids` bring with them: the ones
 *  their captions, notes and table cells name, and so on. */
function withNamedResources<R extends ResourceRefFields>(ids: Iterable<string>, resources: readonly R[]): Set<string> {
  const byId = new Map(resources.map((r) => [r.id, r]));
  const wanted = new Set<string>();
  const queue = [...ids];
  while (queue.length > 0) {
    const id = queue.pop()!;
    if (wanted.has(id) || !byId.has(id)) continue;
    wanted.add(id);
    const r = byId.get(id)!;
    const texts = [r.caption, r.note, ...(r.table?.model.rows.flat().map((c) => c.content) ?? [])].filter((t): t is string => !!t);
    for (const text of texts) queue.push(...resourcesNamedIn(text, byId.keys()));
    for (const cell of r.table?.model.rows.flat() ?? []) if (cell.image?.resourceId) queue.push(cell.image.resourceId);
  }
  return wanted;
}

/** The part's chapters, with their numbers and the resources they use. */
export function partChapters<R extends ResourceRefFields>(part: JoinSide<R>): PartChapterInfo[] {
  const numbers = sideNumbers(part);
  const ids = part.resources.map((r) => r.id);
  return part.chapters.map((c, index) => {
    const used = withNamedResources(resourcesNamedIn(c.markdown, ids), part.resources);
    return { index, title: c.title, number: numbers[index]!, resources: ids.filter((id) => used.has(id)) };
  });
}

export interface ProposeOptions {
  /** Place the chapters with no number too (`at`), instead of leaving them
   *  out: in place of the book's unnumbered chapter of the same title, else
   *  where their place in the part says (see {@link proposedPlace}). */
  placeUnnumbered?: boolean;
}

/** A title compared loosely: case, accents and spacing aside. */
function titleKey(title: string): string {
  return title.normalize('NFD').replace(/\p{M}/gu, '').replace(/\s+/g, ' ').trim().toLowerCase();
}

/** Where a chapter that belongs after chapter `n` goes among chapters
 *  counted by `numbers`: before the first chapter whose file number is above
 *  `n` (after chapter `n` and the unnumbered chapters that follow it, where
 *  files named `NN-…` sort). Past the last numbered chapter it goes right
 *  after it, before the back matter (a bibliography, an index). */
function placeAfter(numbers: readonly (number | null)[], n: number): number {
  const next = chapterFileNumbers(numbers).findIndex((f) => f > n);
  if (next >= 0) return next;
  for (let i = numbers.length - 1; i >= 0; i--) if (numbers[i] !== null) return i + 1;
  return numbers.length;
}

/** Where in the part's book a chapter with no number belongs. */
export interface PartPlace {
  /** The number it goes after, or, with `before`, the one it opens. */
  number: number;
  before?: boolean;
}

/** The book's chapter a chapter with no number is added after (-1: before
 *  the first): after chapter `place.number` (0: the front matter), or right
 *  before it with `place.before`. With no place to go by, at the end. */
export function proposedPlace(book: JoinSide<ResourceRefFields>, place: PartPlace | null): number {
  if (place === null) return book.chapters.length - 1;
  const numbers = bookNumbers(book);
  const own = place.before ? numbers.indexOf(place.number) : -1;
  return (own >= 0 ? own : place.before ? placeAfter(numbers, place.number - 1) : placeAfter(numbers, place.number)) - 1;
}

/** Where each chapter of the part with no number belongs: as `places`
 *  says, else after the numbered chapter before it in the part (or the
 *  part's `start`), else before the next numbered one. Null for a numbered
 *  chapter, and when the part numbers nothing to go by. */
export function partPlaces(part: JoinSide<ResourceRefFields>): (PartPlace | null)[] {
  const numbers = sideNumbers(part);
  if (part.places) return numbers.map((n, i) => (n === null ? part.places![i] ?? null : null));
  let last: number | null = part.start?.h1 ?? null;
  const out = numbers.map((n): PartPlace | null => {
    if (n !== null) {
      last = n;
      return null;
    }
    return last === null ? null : { number: last };
  });
  // A chapter before the part's first numbered one opens it.
  let next: number | null = null;
  for (let i = out.length - 1; i >= 0; i--) {
    if (numbers[i] !== null) next = numbers[i]!;
    else if (out[i] === null && next !== null) out[i] = { number: next, before: true };
  }
  return out;
}

/** What is proposed for each chapter of the part: to take the place of the
 *  book's chapter with its number when the book has one, else to be added
 *  at its place. A chapter with no number is left out, unless
 *  `placeUnnumbered` says to place it. */
export function proposeChoices(book: JoinSide<ResourceRefFields>, part: JoinSide<ResourceRefFields>, options: ProposeOptions = {}): PartChoice[] {
  const bookOwn = bookNumbers(book);
  const numbers = new Set(bookOwn.filter((n): n is number => n !== null));
  const places = options.placeUnnumbered ? partPlaces(part) : [];
  const taken = new Set<number>();
  return partChapters(part).map((c, i) => {
    if (c.number !== null) return { action: numbers.has(c.number) ? 'replace' : 'add', number: c.number };
    if (!options.placeUnnumbered) return { action: 'skip', number: 1 };
    const key = titleKey(c.title);
    const same = book.chapters.findIndex((b, k) => bookOwn[k] === null && !taken.has(k) && key !== '' && titleKey(b.title) === key);
    const number = Math.max(1, places[i]?.number ?? 1);
    if (same >= 0) {
      taken.add(same);
      return { action: 'replace', number, at: same };
    }
    return { action: 'add', number, at: proposedPlace(book, places[i] ?? null) };
  });
}

/** The book's chapter a choice replaces (its position), or -1. */
export function replacedChapter(book: JoinSide<ResourceRefFields>, choice: PartChoice): number {
  if (choice.action !== 'replace') return -1;
  if (choice.at !== undefined) return choice.at;
  return bookNumbers(book).indexOf(choice.number);
}

/** What is wrong with the choices (by the part's chapter, from 0), or an
 *  empty list. One problem per chapter, the first that applies. */
export function choiceProblems(book: JoinSide<ResourceRefFields>, part: JoinSide<ResourceRefFields>, choices: readonly PartChoice[]): { chapter: number; problem: PartProblem }[] {
  const problems: { chapter: number; problem: PartProblem }[] = [];
  const numbers = new Set(bookNumbers(book).filter((n): n is number => n !== null));
  const own = sideNumbers(part);
  const bookOwn = bookNumbers(book);
  const seen = new Set<number>();
  const seenAt = new Set<number>();
  choices.forEach((c, i) => {
    if (c.action === 'skip') return;
    let problem: PartProblem | undefined;
    if (own[i] === null && c.at !== undefined) {
      // Placed by position: in place of an unnumbered chapter of the book, or after one.
      const at = c.at;
      if (!Number.isInteger(at) || at < (c.action === 'add' ? -1 : 0) || at >= book.chapters.length) problem = 'noSuchChapter';
      else if (c.action === 'replace' && bookOwn[at] !== null) problem = 'unnumbered';
      else if (c.action === 'replace' && seenAt.has(at)) problem = 'samePlace';
      if (c.action === 'replace' && Number.isInteger(at)) seenAt.add(at);
      if (problem) problems.push({ chapter: i, problem });
      return;
    }
    if (!Number.isInteger(c.number) || c.number < 1) problem = 'badNumber';
    else if (seen.has(c.number)) problem = 'sameNumber';
    else if (c.action === 'replace' && !numbers.has(c.number)) problem = 'noSuchChapter';
    else if (c.action === 'replace' && own[i] === null) problem = 'unnumbered';
    else if (c.action === 'add' && numbers.has(c.number)) problem = 'sameNumber';
    if (Number.isInteger(c.number)) seen.add(c.number);
    if (problem) problems.push({ chapter: i, problem });
  });
  return problems;
}

/** The part's resources the chosen chapters bring. */
export function broughtResources<R extends ResourceRefFields>(part: JoinSide<R>, choices: readonly PartChoice[]): R[] {
  const ids = part.resources.map((r) => r.id);
  const direct = part.chapters.flatMap((c, i) => (choices[i] && choices[i].action !== 'skip' ? resourcesNamedIn(c.markdown, ids) : []));
  const wanted = withNamedResources(direct, part.resources);
  return part.resources.filter((r) => wanted.has(r.id));
}

/** `id`, or `id-2`, `-3`… when taken. */
function freeId(id: string, taken: Set<string>): string {
  if (!taken.has(id)) return id;
  let n = 2;
  while (taken.has(`${id}-${n}`)) n++;
  return `${id}-${n}`;
}

/** Whether the book keeps using its resource `id` once the chapters at
 *  `replaced` are gone: in another chapter, in its design (a callout's
 *  icon, a page template's picture), or in another of its resources that
 *  the part does not bring in its place. */
function bookKeepsUsing(book: JoinSide<ResourceRefFields>, id: string, replaced: ReadonlySet<number>, brought: ReadonlySet<string>): boolean {
  if (book.chapters.some((c, i) => !replaced.has(i) && resourceIdRanges(c.markdown, id).length > 0)) return true;
  if (configPathsNaming(book.config, id).length > 0) return true;
  // Another resource names it when renaming it there would change something.
  return book.resources.some((r) => r.id !== id && !brought.has(r.id) && renameResourceInResources([r], id, `${id}-`).length > 0);
}

/** The resources the part brings that are named as one of the book's which
 *  stays in use, with the name proposed for each. A resource only the
 *  replaced chapters use is not a clash: the part's takes its place. */
export function resourceClashes(book: JoinSide<ResourceRefFields>, part: JoinSide<ResourceRefFields>, choices: readonly PartChoice[]): { id: string; rename: string }[] {
  const replaced = new Set(choices.map((c) => replacedChapter(book, c)).filter((i) => i >= 0));
  const bookIds = new Set(book.resources.map((r) => r.id));
  const brought = broughtResources(part, choices);
  const broughtIds = new Set(brought.map((r) => r.id));
  const taken = new Set([...bookIds, ...part.resources.map((r) => r.id)]);
  const clashes: { id: string; rename: string }[] = [];
  for (const r of brought) {
    if (!bookIds.has(r.id) || !bookKeepsUsing(book, r.id, replaced, broughtIds)) continue;
    const rename = freeId(r.id, taken);
    taken.add(rename);
    clashes.push({ id: r.id, rename });
  }
  return clashes;
}

/** The clashing resources whose new name (`renames`, else the proposed one)
 *  cannot be used: not an id every reference reads, or taken by another
 *  resource of the book or the part, or given to two of them. */
export function renameProblems(
  book: JoinSide<ResourceRefFields>,
  part: JoinSide<ResourceRefFields>,
  choices: readonly PartChoice[],
  renames: Readonly<Record<string, string>> = {},
): string[] {
  const clashes = resourceClashes(book, part, choices);
  const taken = new Set([...book.resources.map((r) => r.id), ...part.resources.map((r) => r.id)]);
  const names = clashes.map((c) => renames[c.id] ?? c.rename);
  return clashes.filter((c, i) => {
    const name = names[i]!;
    return !RESOURCE_ID_RE.test(name) || name === c.id || (taken.has(name) && name !== c.rename) || names.indexOf(name) !== i;
  }).map((c) => c.id);
}

/** `markdown` with its first numbered level-1 heading given the number `n`
 *  (`{startAt=n}`): the attribute is set, or added to the heading's
 *  attributes, or given them. Front matter and code blocks are never taken
 *  for the heading (the parser finds it). A chapter with no such heading is
 *  left as it is. */
export function withChapterNumber(markdown: string, n: number, config?: PostextConfig): string {
  const body = chapterBody(markdown, config);
  const heading = numberedChapterHeading(body);
  if (!heading) return markdown;
  const start = body.offset + heading.sourceStart;
  const lineEnd = markdown.indexOf('\n', start);
  const end = lineEnd < 0 ? markdown.length : lineEnd;
  const line = markdown.slice(start, end).replace(/[ \t\r]+$/, '');
  const startAt = /(^|\s)startAt\s*=\s*("[^"]*"|'[^']*'|[^\s}]+)/;
  const attrs = line.match(/\{([^{}]*)\}$/);
  let next: string;
  if (!attrs) next = `${line} {startAt=${n}}`;
  else {
    const inside = startAt.test(attrs[1]!) ? attrs[1]!.replace(startAt, `$1startAt=${n}`) : `startAt=${n} ${attrs[1]!.trim()}`.trim();
    next = `${line.slice(0, attrs.index)}{${inside}}`;
  }
  return markdown.slice(0, start) + next + markdown.slice(start + line.length);
}

/** Whether the chapter's numbered heading carries `startAt`. */
function hasStartAt(markdown: string, config?: PostextConfig): boolean {
  return numberedChapterHeading(chapterBody(markdown, config))?.attrs?.startAt !== undefined;
}

/** `number` is the chapter's number in the book; for a chapter with no
 *  number placed by position (`PartChoice.at`), the number of the numbered
 *  chapter before it (0: before the first), which its file is named after. */
export type PartStep =
  /** The book's chapter at `at` (its position before the join) gets the
   *  part's text and title; it keeps its identity (id, history). */
  | { kind: 'replace'; at: number; part: number; title: string; markdown: string; number: number }
  /** A new chapter at `index`, counting the chapters added before it. */
  | { kind: 'add'; index: number; part: number; title: string; markdown: string; number: number };

export interface PartJoinPlan<R extends ResourceRefFields = Resource> {
  /** In the order to apply them. */
  steps: PartStep[];
  /** The part's resources, renamed, to add or put in place of the book's
   *  with the same id. */
  resources: R[];
  /** Clashing resources and the id each takes. */
  renamed: { from: string; to: string }[];
  /** The book's font families with the part's missing ones added, when it
   *  lacks any; undefined when nothing is missing. */
  customFonts?: CustomFontFamily[];
  /** The part's families the book did not have. */
  fontsAdded: string[];
}

/** What to change in the book to join the chosen chapters of the part, the
 *  clashing resources renamed as `renames` says (a clash it leaves out
 *  takes the proposed name). Throws when the choices or the names do not
 *  fit (see {@link choiceProblems}, {@link renameProblems}). */
export function planPartJoin<R extends ResourceRefFields>(
  book: JoinSide<ResourceRefFields>,
  part: JoinSide<R>,
  choices: readonly PartChoice[],
  renames: Readonly<Record<string, string>> = {},
): PartJoinPlan<R> {
  if (choices.length !== part.chapters.length) throw new Error(`The part has ${part.chapters.length} chapter(s): give one choice for each.`);
  const problems = choiceProblems(book, part, choices);
  if (problems.length > 0) throw new Error(`The choices do not fit the book: ${problems.map((p) => `chapter ${p.chapter + 1} ${p.problem}`).join(', ')}.`);
  const badNames = renameProblems(book, part, choices, renames);
  if (badNames.length > 0) throw new Error(`These resources cannot take the names given: ${badNames.join(', ')}.`);
  const renamed = resourceClashes(book, part, choices).map((c) => ({ from: c.id, to: renames[c.id] ?? c.rename }));

  // The resources brought, renamed, and every reference to them with them.
  let resources = broughtResources(part, choices);
  const texts = part.chapters.map((c) => c.markdown);
  for (const { from, to } of renamed) {
    texts.forEach((t, i) => { texts[i] = withResourceRenamed(t, from, to); });
    const rewritten = new Map(renameResourceInResources(resources, from, to).map((x) => [x.resource.id, x.resource]));
    resources = resources.map((r) => (r.id === from ? { ...r, id: to } : (rewritten.get(r.id) ?? r)));
  }

  // The steps, in the order of the numbers: an added chapter goes before the
  // first chapter numbered above it (a chapter with no number counts as the
  // one before it), or past the last numbered one before the back matter,
  // counting those added already.
  const numbers = bookNumbers(book);
  const own = sideNumbers(part);
  // The chapters placed by position (no number: see PartChoice.at) go once
  // the numbered ones are in, in the part's order.
  const placed = (c: PartChoice, i: number) => own[i] === null && c.at !== undefined;
  const chosen = choices.map((c, i) => ({ c, i })).filter(({ c }) => c.action !== 'skip');
  const order = chosen.filter(({ c, i }) => !placed(c, i)).sort((a, b) => a.c.number - b.c.number);
  // The book as it will be: each entry the number it is counted by (null:
  // none) and, for a chapter of the part, which one.
  const book2: { number: number | null; part?: number; orig?: number }[] = numbers.map((number, orig) => ({ number, orig }));
  const steps: PartStep[] = [];
  for (const { c, i } of order) {
    const title = part.chapters[i]!.title;
    if (c.action === 'replace') {
      const at = numbers.indexOf(c.number);
      book2[book2.findIndex((b) => b.orig === at)] = { number: c.number, part: i, orig: at };
      steps.push({ kind: 'replace', at, part: i, title, markdown: texts[i]!, number: c.number });
    } else {
      const index = placeAfter(book2.map((b) => b.number), c.number);
      book2.splice(index, 0, { number: own[i] === null ? null : c.number, part: i });
      steps.push({ kind: 'add', index, part: i, title, markdown: texts[i]!, number: c.number });
    }
  }
  for (const { c, i } of chosen.filter(({ c, i }) => placed(c, i))) {
    const title = part.chapters[i]!.title;
    const at = c.at!;
    if (c.action === 'replace') {
      book2[book2.findIndex((b) => b.orig === at)] = { number: null, part: i, orig: at };
      steps.push({ kind: 'replace', at, part: i, title, markdown: texts[i]!, number: c.number });
    } else {
      // Right after its chapter, in the part's order among the part's
      // chapters added there too (a new chapter 3 then the epilogue that
      // follows it in the part, both after the book's chapter 2).
      let index = at < 0 ? 0 : book2.findIndex((b) => b.orig === at) + 1;
      while (index < book2.length && book2[index]!.orig === undefined && book2[index]!.part! < i) index++;
      book2.splice(index, 0, { number: null, part: i });
      steps.push({ kind: 'add', index, part: i, title, markdown: texts[i]!, number: c.number });
    }
  }
  // A chapter placed by position counts as the numbered chapter before it
  // (0: before the first), the number its file is named after.
  const fileNumbers = chapterFileNumbers(book2.map((b) => b.number));
  for (const step of steps) {
    if (placed(choices[step.part]!, step.part)) step.number = fileNumbers[book2.findIndex((b) => b.part === step.part)]!;
  }
  // Each heading brought in gets the number it goes to, when its place does
  // not give it that number already or it states one of its own.
  let counter = book.start?.h1 ?? 0;
  const natural = new Map<number, number>();
  for (const entry of book2) {
    if (entry.number === null) continue;
    if (entry.part !== undefined) natural.set(entry.part, counter + 1);
    counter = entry.number;
  }
  for (const step of steps) {
    if (own[step.part] === null) continue;
    const needs = natural.get(step.part) !== step.number || hasStartAt(step.markdown, part.config);
    if (needs) step.markdown = withChapterNumber(step.markdown, step.number, part.config);
  }

  // The fonts: the part's families the book has no family of that name for.
  const bookFonts = book.config.customFonts ?? [];
  const missing = (part.config.customFonts ?? []).filter((f) => !bookFonts.some((o) => o.name.toLowerCase() === f.name.toLowerCase()));
  return {
    steps,
    resources,
    renamed,
    ...(missing.length > 0 ? { customFonts: [...bookFonts, ...missing] } : {}),
    fontsAdded: missing.map((f) => f.name),
  };
}
