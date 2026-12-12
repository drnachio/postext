// What changed between two builds of a book, page by page (#1963): the
// pages of each are matched in order on their `places` digests (a page set
// exactly as before), and what lies between two matches is paired up in
// order. A paired page whose lines read the same but stand elsewhere has
// `moved`; one whose lines changed has `changed`; the rest of a run was
// `added` or `removed`.

import type { PageDigest } from '../layoutDigest';

export type PageChange =
  | { kind: 'changed' | 'moved'; before: PageDigest; after: PageDigest }
  | { kind: 'added'; after: PageDigest }
  | { kind: 'removed'; before: PageDigest };

export interface PageDiff {
  pagesBefore: number;
  pagesAfter: number;
  unchanged: number;
  changes: PageChange[];
  /** Per chapter (1-based, of the head build): pages before and after. */
  chapters: { chapter: number; before: number; after: number; changed: number }[];
}

/** The longest common subsequence of `a` and `b` on `key`: matched index pairs. */
function lcs<T>(a: readonly T[], b: readonly T[], key: (x: T) => string): [number, number][] {
  const n = a.length;
  const m = b.length;
  // A book of thousands of pages: the table in one typed array.
  const t = new Uint32Array((n + 1) * (m + 1));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      t[i * (m + 1) + j] = key(a[i]!) === key(b[j]!)
        ? t[(i + 1) * (m + 1) + j + 1]! + 1
        : Math.max(t[(i + 1) * (m + 1) + j]!, t[i * (m + 1) + j + 1]!);
    }
  }
  const out: [number, number][] = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (key(a[i]!) === key(b[j]!)) { out.push([i, j]); i++; j++; }
    else if (t[(i + 1) * (m + 1) + j]! >= t[i * (m + 1) + j + 1]!) i++;
    else j++;
  }
  return out;
}

/** Matched pages: the common head and tail first, the middle by LCS (or
 *  in order, when the middle is too large for the table). */
function matchPages(a: readonly PageDigest[], b: readonly PageDigest[]): [number, number][] {
  const key = (p: PageDigest) => `${p.chapter}|${p.places}`;
  let head = 0;
  while (head < a.length && head < b.length && key(a[head]!) === key(b[head]!)) head++;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && key(a[a.length - 1 - tail]!) === key(b[b.length - 1 - tail]!)) tail++;
  const midA = a.slice(head, a.length - tail);
  const midB = b.slice(head, b.length - tail);
  const out: [number, number][] = Array.from({ length: head }, (_, k) => [k, k]);
  const mid = (midA.length + 1) * (midB.length + 1) <= 25_000_000 ? lcs(midA, midB, key) : [];
  for (const [x, y] of mid) out.push([x + head, y + head]);
  for (let k = tail; k > 0; k--) out.push([a.length - k, b.length - k]);
  return out;
}

export function diffPages(before: readonly PageDigest[], after: readonly PageDigest[]): PageDiff {
  const matches = matchPages(before, after);
  const changes: PageChange[] = [];
  let i = 0;
  let j = 0;
  const gap = (iEnd: number, jEnd: number) => {
    while (i < iEnd && j < jEnd) {
      const b = before[i++]!;
      const a = after[j++]!;
      changes.push({ kind: b.text === a.text ? 'moved' : 'changed', before: b, after: a });
    }
    while (i < iEnd) changes.push({ kind: 'removed', before: before[i++]! });
    while (j < jEnd) changes.push({ kind: 'added', after: after[j++]! });
  };
  for (const [mi, mj] of matches) {
    gap(mi, mj);
    i = mi + 1;
    j = mj + 1;
  }
  gap(before.length, after.length);
  const chapterCount = Math.max(0, ...before.map((p) => p.chapter), ...after.map((p) => p.chapter));
  const chapters = Array.from({ length: chapterCount }, (_, k) => {
    const chapter = k + 1;
    return {
      chapter,
      before: before.filter((p) => p.chapter === chapter).length,
      after: after.filter((p) => p.chapter === chapter).length,
      changed: changes.filter((c) => ('after' in c ? c.after.chapter : c.before.chapter) === chapter).length,
    };
  });
  return { pagesBefore: before.length, pagesAfter: after.length, unchanged: matches.length, changes, chapters };
}

/** A Markdown summary of a diff, for a pull request comment or a job summary. */
export function diffMarkdown(diff: PageDiff, opts: { title?: string; images?: (c: PageChange) => string | undefined } = {}): string {
  const count = (kind: PageChange['kind']) => diff.changes.filter((c) => c.kind === kind).length;
  const lines = [
    `### ${opts.title ?? 'Page changes'}`,
    '',
    diff.changes.length === 0
      ? `No page changed (${diff.pagesAfter} pages).`
      : `${diff.pagesBefore} → ${diff.pagesAfter} pages: ${count('changed')} changed, ${count('moved')} moved, ${count('added')} added, ${count('removed')} removed, ${diff.unchanged} unchanged.`,
  ];
  const touched = diff.chapters.filter((c) => c.changed > 0 || c.before !== c.after);
  if (touched.length > 0) {
    lines.push('', '| Chapter | Pages before | Pages after | Changed |', '|---:|---:|---:|---:|');
    for (const c of touched) lines.push(`| ${c.chapter} | ${c.before} | ${c.after} | ${c.changed} |`);
  }
  if (diff.changes.length > 0) {
    lines.push('', '| Page | Change | Preview |', '|---|---|---|');
    for (const c of diff.changes) {
      const where = c.kind === 'added' ? `new ${c.after.label}` : c.kind === 'removed' ? `${c.before.label} (gone)` : c.before.label === c.after.label ? c.after.label : `${c.before.label} → ${c.after.label}`;
      const img = opts.images?.(c);
      lines.push(`| ${where} | ${c.kind} | ${img ?? ''} |`);
    }
  }
  return `${lines.join('\n')}\n`;
}
