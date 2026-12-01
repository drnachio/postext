// Chapters of a book brought up to date from a file (a `.postext` bundle
// or a Markdown file): each incoming chapter paired with the chapter of the
// book it replaces, what replacing it would change, and the changes that
// do it as one step of the Sandbox's history. The book's design, fonts and
// other chapters are left alone: of a bundle, only its chapters' text and
// the resources those chapters name are taken. Nothing here touches
// storage or the DOM; reading the file and storing its pictures is
// ./readUpdate's.

import { parseMarkdown, type Resource } from 'postext';
import { h1Count, newChapter } from '../book/chapterOps.js';
import { minimalChange } from '../book/textChanges.js';
import type { Chapter } from '../book/types.js';
import type { SandboxAction } from '../context/SandboxContext.js';
import { applyViewerEdit } from '../editor/viewerEdits.js';
import type { HistoryGroup, SandboxHistory } from '../history/sandboxHistory.js';
import type { LoadedPresetBlob } from '../presets/types.js';
import type { OriginNote } from './origin.js';

/** A chapter of the file, as its title and text (and, once written, the
 *  fingerprint it is based on: see `Chapter.baseHash`). */
export interface IncomingChapter {
  title: string;
  markdown: string;
  baseHash?: string;
}

/** What a file brings: its chapters, and (a bundle's) the resources and
 *  the bytes of their pictures, under file ids of their own. */
export interface ChapterUpdateSource {
  name: string;
  kind: 'markdown' | 'bundle';
  chapters: IncomingChapter[];
  resources: Resource[];
  blobs: LoadedPresetBlob[];
  /** Where a bundle says it comes from (its `origin.json`). */
  origin?: OriginNote;
}

/** Where an incoming chapter goes: in place of a chapter of the book (its
 *  id kept, so its layout records hold), as a new chapter at the end, or
 *  nowhere. */
export type UpdateTarget = { kind: 'chapter'; id: string } | { kind: 'append' } | { kind: 'skip' };

/** The book as an update reads it (the Sandbox's state). */
export interface ChapterUpdateBook {
  chapters: readonly Chapter[];
  activeChapterId: string;
  /** The chapter on screen (mirrors its entry in `chapters`). */
  markdown: string;
  resources: readonly Resource[];
}

/** A chapter's text as the book holds it now. */
function textOf(book: ChapterUpdateBook, id: string): string | undefined {
  if (id === book.activeChapterId) return book.markdown;
  return book.chapters.find((c) => c.id === id)?.markdown;
}

/** A title as titles are compared: no case, no accents, single spaces. */
export function titleKey(title: string): string {
  return title.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/\s+/g, ' ').trim();
}

/** Front matter (a title page, a dedication): a chapter that opens no
 *  level-1 heading. Chapters are paired by position among their own kind. */
const isPreliminary = (markdown: string): boolean => h1Count(markdown) === 0;

/**
 * Where each incoming chapter goes unless the person says otherwise. A
 * Markdown file replaces the chapter on screen. A bundle's chapter
 * replaces the book's chapter with the same title (compared by
 * {@link titleKey}); failing that, the one at the same position counting
 * only chapters (or only front matter, for front matter); failing that,
 * it goes at the end. No chapter of the book is proposed twice.
 */
export function proposeTargets(source: Pick<ChapterUpdateSource, 'kind' | 'chapters'>, book: Pick<ChapterUpdateBook, 'chapters' | 'activeChapterId'>): UpdateTarget[] {
  if (source.kind === 'markdown') {
    return source.chapters.map((_, i): UpdateTarget => (i === 0 ? { kind: 'chapter', id: book.activeChapterId } : { kind: 'append' }));
  }
  const taken = new Set<string>();
  const out: (UpdateTarget | null)[] = source.chapters.map((c) => {
    const key = titleKey(c.title);
    const same = book.chapters.find((b) => !taken.has(b.id) && titleKey(b.title) === key);
    if (!same) return null;
    taken.add(same.id);
    return { kind: 'chapter', id: same.id };
  });
  const prelim = (cs: readonly { markdown: string }[], p: boolean) => cs.filter((c) => isPreliminary(c.markdown) === p);
  return out.map((t, i): UpdateTarget => {
    if (t) return t;
    const incoming = source.chapters[i]!;
    const kind = isPreliminary(incoming.markdown);
    const position = prelim(source.chapters.slice(0, i), kind).length;
    const at = prelim(book.chapters, kind)[position] as Chapter | undefined;
    if (at && !taken.has(at.id)) {
      taken.add(at.id);
      return { kind: 'chapter', id: at.id };
    }
    return { kind: 'append' };
  });
}

/** The resources a text names: by a `::resource` block or a comic panel's
 *  art (`blocks`), and by a `:ref` / `\ref` (`refs`, which may name an
 *  anchor instead). The engine's parser decides, so a reference quoted in
 *  code is not one. */
export function resourceRefsIn(markdown: string): { blocks: Set<string>; refs: Set<string> } {
  const blocks = new Set<string>();
  const refs = new Set<string>();
  for (const block of parseMarkdown(markdown)) {
    if (block.type === 'resourceBlock' && block.resourceId) blocks.add(block.resourceId);
    for (const panel of block.comic?.panels ?? []) {
      const art = panel.attrs.art?.trim();
      if (art) blocks.add(art);
    }
    for (const span of block.spans) if (span.ref?.resourceId) refs.add(span.ref.resourceId);
  }
  return { blocks, refs };
}

/** The anchors a text sets (`{#id}` on a heading, a container or a span):
 *  a `:ref` to one is no missing resource. A cheap reading, good enough
 *  for a warning. */
export function anchorIdsIn(markdown: string): Set<string> {
  const out = new Set<string>();
  const text = markdown.replace(/:ref\{[^}]*\}|::resource\{[^}]*\}/g, '');
  for (const m of text.matchAll(/\{[^}\n]*?#([\p{L}\p{N}_][\p{L}\p{N}_.:-]*)/gu)) out.add(m[1]!);
  return out;
}

/** Lines of one text not in the other (as many times as they occur), the
 *  larger side: about how many lines changed, moved lines aside. */
export function changedLineCount(before: string, after: string): number {
  const left = new Map<string, number>();
  for (const line of before.split('\n')) left.set(line, (left.get(line) ?? 0) + 1);
  let added = 0;
  for (const line of after.split('\n')) {
    const n = left.get(line) ?? 0;
    if (n > 0) left.set(line, n - 1);
    else added++;
  }
  let removed = 0;
  for (const n of left.values()) removed += n;
  return Math.max(added, removed);
}

/** What one row of the update does. */
export interface UpdateRowSummary {
  target: UpdateTarget;
  /** The chapter's text changes (always, for a new chapter). */
  textChanged: boolean;
  /** About how many lines differ (see {@link changedLineCount}). */
  changedLines: number;
  /** Resources the chapter names that the file brings: new to the book,
   *  in place of the book's (same id), or the same as the book's. */
  added: string[];
  replaced: string[];
  unchanged: string[];
  /** Ids the chapter names that neither the book nor the file has: its
   *  references will print as missing. */
  missing: string[];
  /** Resources the chapter it replaces named and it no longer does: kept
   *  in the book. */
  unused: string[];
  /** An earlier row replaces the same chapter: this one is left out. */
  duplicate: boolean;
}

const sorted = (ids: Iterable<string>): string[] => [...ids].sort((a, b) => a.localeCompare(b));

/** Whether row `i` goes in: a row that is skipped, or names the chapter an
 *  earlier row already replaces, does not. */
function liveRows(targets: readonly UpdateTarget[]): boolean[] {
  const seen = new Set<string>();
  return targets.map((t) => {
    if (t.kind === 'skip') return false;
    if (t.kind === 'append') return true;
    if (seen.has(t.id)) return false;
    seen.add(t.id);
    return true;
  });
}

/** The resources of the file a chapter's text names. */
function namedResources(source: ChapterUpdateSource, markdown: string): Resource[] {
  const { blocks, refs } = resourceRefsIn(markdown);
  return source.resources.filter((r) => blocks.has(r.id) || refs.has(r.id));
}

/** What each row would do, against the book as it stands. `unchanged`:
 *  ids of the file's resources equal to the book's (`unchangedResources`). */
export function summarizeUpdate(
  source: ChapterUpdateSource,
  targets: readonly UpdateTarget[],
  book: ChapterUpdateBook,
  unchanged: ReadonlySet<string> = new Set(),
): UpdateRowSummary[] {
  const live = liveRows(targets);
  const inBook = new Set(book.resources.map((r) => r.id));
  const brought = new Set<string>();
  source.chapters.forEach((c, i) => {
    if (live[i]) for (const r of namedResources(source, c.markdown)) brought.add(r.id);
  });
  // The anchors of the book once updated: of its chapters, and of the
  // incoming ones (a moved heading still counts).
  const anchors = new Set<string>();
  for (const c of book.chapters) for (const a of anchorIdsIn(textOf(book, c.id) ?? c.markdown)) anchors.add(a);
  source.chapters.forEach((c, i) => {
    if (live[i]) for (const a of anchorIdsIn(c.markdown)) anchors.add(a);
  });

  return source.chapters.map((c, i): UpdateRowSummary => {
    const target = targets[i] ?? { kind: 'skip' };
    const duplicate = target.kind === 'chapter' && !live[i];
    const empty: UpdateRowSummary = { target, textChanged: false, changedLines: 0, added: [], replaced: [], unchanged: [], missing: [], unused: [], duplicate };
    if (!live[i]) return empty;
    const old = target.kind === 'chapter' ? textOf(book, target.id) ?? '' : '';
    const named = namedResources(source, c.markdown).map((r) => r.id);
    const { blocks, refs } = resourceRefsIn(c.markdown);
    const missing = new Set<string>();
    for (const id of blocks) if (!inBook.has(id) && !brought.has(id)) missing.add(id);
    for (const id of refs) if (!inBook.has(id) && !brought.has(id) && !anchors.has(id)) missing.add(id);
    let unused: string[] = [];
    if (target.kind === 'chapter') {
      const before = resourceRefsIn(old);
      const now = new Set([...blocks, ...refs]);
      unused = sorted(new Set([...before.blocks, ...before.refs].filter((id) => inBook.has(id) && !now.has(id))));
    }
    const textChanged = target.kind === 'append' || old !== c.markdown;
    return {
      target,
      textChanged,
      changedLines: target.kind === 'append' ? c.markdown.split('\n').length : textChanged ? changedLineCount(old, c.markdown) : 0,
      added: sorted(named.filter((id) => !inBook.has(id))),
      replaced: sorted(named.filter((id) => inBook.has(id) && !unchanged.has(id))),
      unchanged: sorted(named.filter((id) => inBook.has(id) && unchanged.has(id))),
      missing: sorted(missing),
      unused,
      duplicate,
    };
  });
}

/** What applying an update writes. */
export interface ChapterUpdatePlan {
  /** Chapters whose text changes: id → new text. */
  texts: Map<string, string>;
  /** Chapters added at the end of the book, in order. */
  appended: IncomingChapter[];
  /** Resources written, new or in place of the book's (by id). */
  resources: Resource[];
  /** The pictures those resources hold, to store first. */
  blobs: LoadedPresetBlob[];
  /** The base fingerprint of each chapter of the book a row goes to (the
   *  incoming text's): after the update the book and the file agree. */
  bases: Map<string, string>;
}

/** Every `fileId` a value holds, at any depth. */
export function fileIdsOf(value: unknown, out: string[] = []): string[] {
  if (Array.isArray(value)) for (const v of value) fileIdsOf(v, out);
  else if (value && typeof value === 'object') {
    for (const [k, v] of Object.entries(value)) {
      if (k === 'fileId' && typeof v === 'string') out.push(v);
      else fileIdsOf(v, out);
    }
  }
  return out;
}

export function chapterUpdatePlan(
  source: ChapterUpdateSource,
  targets: readonly UpdateTarget[],
  book: ChapterUpdateBook,
  unchanged: ReadonlySet<string> = new Set(),
  /** The fingerprint of each incoming chapter (`chapterHash`), by row. */
  hashes: readonly string[] = [],
): ChapterUpdatePlan {
  const live = liveRows(targets);
  const texts = new Map<string, string>();
  const bases = new Map<string, string>();
  const appended: IncomingChapter[] = [];
  const resources = new Map<string, Resource>();
  source.chapters.forEach((c, i) => {
    const t = targets[i];
    if (!live[i] || !t) return;
    if (t.kind === 'chapter') {
      const old = textOf(book, t.id);
      if (old === undefined) return;
      if (old !== c.markdown) texts.set(t.id, c.markdown);
      if (hashes[i]) bases.set(t.id, hashes[i]);
    } else if (t.kind === 'append') appended.push(hashes[i] ? { ...c, baseHash: hashes[i] } : c);
    for (const r of namedResources(source, c.markdown)) if (!unchanged.has(r.id)) resources.set(r.id, r);
  });
  const files = new Set([...resources.values()].flatMap((r) => fileIdsOf(r)));
  return { texts, appended, resources: [...resources.values()], blobs: source.blobs.filter((b) => files.has(b.fileId)), bases };
}

/** Whether applying the plan changes the book. */
export const planChanges = (p: ChapterUpdatePlan): boolean => p.texts.size > 0 || p.appended.length > 0 || p.resources.length > 0;

/** A resource with what does not tell two copies apart (file ids, dates)
 *  left out, keys sorted. */
function resourceKey(value: unknown): string {
  const strip = (v: unknown): unknown => {
    if (Array.isArray(v)) return v.map(strip);
    if (!v || typeof v !== 'object') return v;
    const out: Record<string, unknown> = {};
    for (const k of Object.keys(v).sort()) {
      if (k === 'fileId' || k === 'createdAt' || k === 'updatedAt') continue;
      out[k] = strip((v as Record<string, unknown>)[k]);
    }
    return out;
  };
  return JSON.stringify(strip(value));
}

const sameBytes = (a: ArrayBuffer | Uint8Array, b: ArrayBuffer | Uint8Array): boolean => {
  const x = a instanceof Uint8Array ? a : new Uint8Array(a);
  const y = b instanceof Uint8Array ? b : new Uint8Array(b);
  if (x.length !== y.length) return false;
  for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return false;
  return true;
};

/** The ids of the file's resources that are the book's as they are: the
 *  same settings and the same picture bytes (`readBlob` reads the book's).
 *  A bundle carries every figure of a chapter; these are not written. */
export async function unchangedResources(
  source: Pick<ChapterUpdateSource, 'resources' | 'blobs'>,
  book: Pick<ChapterUpdateBook, 'resources'>,
  readBlob: (fileId: string) => Promise<ArrayBuffer | Uint8Array | null>,
): Promise<Set<string>> {
  const out = new Set<string>();
  const bytes = new Map(source.blobs.map((b) => [b.fileId, b.bytes]));
  for (const r of source.resources) {
    const old = book.resources.find((x) => x.id === r.id);
    if (!old || resourceKey(old) !== resourceKey(r)) continue;
    const before = fileIdsOf(old);
    const after = fileIdsOf(r);
    if (before.length !== after.length) continue;
    let same = true;
    for (let k = 0; k < before.length && same; k++) {
      const next = bytes.get(after[k]!);
      const prev = before[k] === after[k] ? next : await readBlob(before[k]!).catch(() => null);
      same = !!next && !!prev && sameBytes(prev, next);
    }
    if (same) out.add(r.id);
  }
  return out;
}

/** What applying an update wrote. */
export interface ChapterUpdateWritten {
  chapters: string[];
  appended: string[];
  resources: string[];
  /** The history group gathering the steps (closes by itself). */
  group: HistoryGroup | null;
}

/**
 * Write a plan into the book (its pictures already stored): the resources
 * first, so the new text finds them, then each chapter's text as one edit
 * (the chapter on screen through its editor, last), then the new chapters.
 * The texts and the resources that were in the book are gathered into one
 * step of the history, which Cmd/Ctrl+Z takes back whole; the chapters and
 * resources added are not in the history (no change of the book's
 * structure is), and stay; the base fingerprints set go back with the
 * texts.
 */
export function writeChapterUpdate(
  dispatch: (action: SandboxAction) => void,
  history: Pick<SandboxHistory, 'group'> | null | undefined,
  book: ChapterUpdateBook,
  plan: ChapterUpdatePlan,
  ids: () => string,
  now = Date.now(),
): ChapterUpdateWritten {
  const edits: { id: string; from: string; to: string }[] = [];
  for (const c of book.chapters) {
    const to = plan.texts.get(c.id);
    const from = textOf(book, c.id);
    if (to !== undefined && from !== undefined && to !== from) edits.push({ id: c.id, from, to });
  }
  edits.sort((a, b) => Number(a.id === book.activeChapterId) - Number(b.id === book.activeChapterId));
  const inBook = new Set(book.resources.map((r) => r.id));
  const replaced = plan.resources.filter((r) => inBook.has(r.id)).map((r) => r.id);
  // The bases set go back with the texts when the update is undone.
  const before = Object.fromEntries([...plan.bases.keys()].map((id) => [id, book.chapters.find((c) => c.id === id)?.baseHash ?? null]));
  const bases = plan.bases.size > 0 ? { before, after: Object.fromEntries(plan.bases) } : undefined;
  const group = edits.length + replaced.length > 0
    ? history?.group('update', { chapters: edits.map((e) => e.id), resources: replaced, ...(bases ? { bases } : {}) }) ?? null
    : null;
  for (const r of plan.resources) {
    const prior = book.resources.find((x) => x.id === r.id);
    const payload = { ...r, createdAt: prior?.createdAt ?? now, updatedAt: now };
    dispatch(prior ? { type: 'UPSERT_RESOURCE', payload, history: { merge: false } } : { type: 'UPSERT_RESOURCE', payload });
  }
  for (const e of edits) {
    const change = minimalChange(e.from, e.to)!;
    if (e.id === book.activeChapterId) applyViewerEdit(dispatch, e.id, [change], e.from.length);
    else dispatch({ type: 'EDIT_CHAPTER_MARKDOWN', payload: { chapterId: e.id, changes: [change], baseLength: e.from.length } });
  }
  if (plan.bases.size > 0) dispatch({ type: 'SET_CHAPTER_BASE_HASHES', payload: Object.fromEntries(plan.bases) });
  const appended = plan.appended.map((c, k) => {
    const chapter = { ...newChapter(ids(), c.title, c.markdown, now), ...(c.baseHash ? { baseHash: c.baseHash } : {}) };
    dispatch({ type: 'ADD_CHAPTER', payload: { chapter, index: book.chapters.length + k, activate: false } });
    return chapter.id;
  });
  return { chapters: edits.map((e) => e.id), appended, resources: plan.resources.map((r) => r.id), group };
}
