// A run-in or proof mark can share a caret with the first or last
// authored character in an older facsimile (#2650). Keep generated
// units out of both the text diff and formatting edits.
import type { BlockView } from './blocks.js';

const gap = (s: string) => /^[\t\n\r \u00A0\u2028\u202F]$/.test(s);
const ink = (s: string) => /[^\t\n\r \u00A0\u2028\u202F\-\u00AD\u2010\u0640]/.test(s);
const boundary = (s: string, i: number) => i === s.length || !/[\uDC00-\uDFFF]/.test(s[i]!);

function tailStart({ O, M }: BlockView, source: string): number {
  const size = M.length;
  const last = M[size - 1]!;
  let start = size - 1;
  while (start > 0 && M[start - 1] === last) start--;
  if (last < 0) return ink(O.slice(start)) ? start : size;
  // A justified separator was recorded as a tab. An unexpanded
  // separator is an ordinary space with the same repeated address.
  for (let i = start + 1; i < size - 1; i++) {
    // The entire prefix can have the same address for a one-letter
    // paragraph. Ignore other spaces inside the label.
    if ((i === start + 1 || O[i] === '\t') && gap(O[i]!) && source[last] === O[i - 1] &&
        boundary(source, last + 1) && boundary(O, i)) return i;
  }
  return size;
}

function leading({ O, M, atoms }: BlockView, source: string, end: number): number {
  if (!end) return 0;
  const first = M[0]!;
  if (first < 0) {
    let n = 0;
    while (n < end && M[n]! < 0) n++;
    return ink(O.slice(0, n)) ? n : 0;
  }
  const limit = Math.min(end, atoms[0]?.a0 ?? end);
  if (!limit || end < 2 || M[1] !== first) return 0;
  let n = 0, last = 0;
  while (n < limit && (M[n] === first || M[n]! < 0)) {
    if (M[n] === first) last = n;
    n++;
  }
  if (n === limit && n < end && M[n] === first) return n;
  // A generated paragraph before a list can point at the list marker.
  // Only restore the first body unit at the actual word boundary.
  return last > 0 && gap(O[last - 1]!) && source[first] === O[last] &&
    boundary(source, first) && boundary(O, last) ? last : n;
}

export function protectStatement(
  v: BlockView, original: () => string | undefined, inside: (source: string, at: [number, number]) => ReadonlySet<number> | undefined,
): void {
  if (!/^(?:body|quote|list)$/.test(v.frags[0]?.role ?? '')) return;
  const { O, M } = v;
  const n = M.length;
  if (!n || (M[0]! >= 0 && M[n - 1]! >= 0 && M[0] !== M[1] && M[n - 1] !== M[n - 2])) return;
  const base = original();
  if (!base) return;
  const end = tailStart(v, base);
  let start = leading(v, base, end);
  if (!start && end === n) return;
  const starts = inside(base, v.range);
  if (!starts) return;
  // A list marker or a fence can be identical to the last printed glyph.
  if (start > 0 && start + 1 === end && M[0] === M[start] && !starts.has(M[start]!)) start = end;
  v.statement = [start, end];
  const tab = v.atoms.at(-1);
  if (tab && tab.kind === 'tab' && tab.a0 === end && O[end] === '\t' && end > 0 &&
      M[end - 1] === tab.start && M[end] === tab.start && tab.end === tab.start + 1) {
    v.atoms.pop();
    v.atomOf.fill(-1, tab.a0, tab.a1);
  }
  M.fill(-1, 0, start);
  M.fill(-1, end);
}
