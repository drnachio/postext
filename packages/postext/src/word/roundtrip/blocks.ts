// Logical blocks of an export: the map's fragments grouped by `block` and
// joined in part order, beside the text Word now holds for them. A block
// is what the character diff runs over, so an edit across a column or page
// break (a word hyphenated into the next text box) is one hunk.

import type { FragmentTarget, MapFragment } from '../anchors/types.js';
import type { ReadChar, ReadFragment } from './reading/read.js';
import { markdownOf } from './added.js';
import { makeKey } from './markup.js';
import { fixedTitle, directiveFields, directiveProperty, type DirectiveField } from './fields/directiveFields.js';
import { headingFields, type HeadingField } from './fields/headingField.js';
import { FixedEmphasis } from './fixedEmphasis.js';
import { protectStatement } from './statement.js';
import { PARA_CHAR } from './reading/walk.js';

export interface BlockAtom {
  /** Extent in the exported text. */
  a0: number;
  a1: number;
  /** Source range. */
  start: number;
  end: number;
  kind: string;
  /** Canonical OMML hash the writer recorded (maths). */
  hash?: string;
}

export interface BlockView {
  id: string;
  field?: HeadingField;
  directive?: DirectiveField;
  /** Authored title painted with the length-preserving case transform. */
  titleCaps?: true;
  /** Text inside a code block already has a literal grammar. */
  listing?: true;
  /** Visible limits of authored text beside a generated statement. */
  statement?: [number, number];
  target: FragmentTarget;
  frags: MapFragment[];
  /** Exported text, source offset per code unit, format key per code unit. */
  O: string;
  M: number[];
  OK: string[];
  atomOf: Int32Array;
  atoms: BlockAtom[];
  /** Matching generated closing breaks in exported and returned UTF-16. */
  closing?: [number, number][];
  /** Text read back, format key, TeX of equations, tracked insertion. */
  N: string;
  NK: string[];
  NT: (string | undefined)[];
  /** Canonical OMML hash of each equation read back. */
  NH: (string | undefined)[];
  /** Which characters read back are atom holders, when the file marks
   *  them (`ReadDocx.holders`). */
  NHeld?: boolean[];
  NTracked: boolean[];
  /** The note a reference typed in the editor calls: an id for it (the
   *  file's own number for the note) and its text as Markdown. */
  NNote: ({ id: string; text: string } | undefined)[];
  /** Definitions of the notes the block's edits add (`[^w3]: …`). */
  noteDefs?: string[];
  /** The look of each character as written and as read back, styles
   *  counted in (`looks.ts`): set when the map was written again from the
   *  book and every fragment of the block told its looks. */
  OL?: string[];
  emphasis?: FixedEmphasis;
  NL?: string[];
  /** Positions in N where tracked-deleted text stood. */
  dels: number[];
  /** Fragment and offset in N where each fragment's text starts. */
  starts: Map<string, number>;
  /** Every fragment's bookmark is gone. */
  missing: boolean;
  /** The block's one fragment was replaced whole in an editor that took
   *  its bookmark away (`lost.ts`). */
  replaced?: true;
  /** Paragraph ordinals of the first and last fragments found. */
  startPara: number;
  endPara: number;
  range: [number, number];
}

function sameTarget(a: FragmentTarget, b: FragmentTarget): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** Blocks in reading order (first appearance in the map). */
export function buildBlocks(
  fragments: readonly MapFragment[],
  read: ReadonlyMap<string, ReadFragment>,
  holders = false,
  newNotes?: ReadonlyMap<string, readonly ReadChar[]>,
  looks?: ReadonlyMap<string, readonly string[]>,
  source?: (f: MapFragment) => string | undefined,
  fixed = false,
): BlockView[] {
  const fieldOf = headingFields();
  const { atRange: directiveAt, insideCallout } = directiveFields();
  const groups = new Map<string, MapFragment[]>();
  for (const f of fragments) {
    let g = groups.get(f.block);
    if (!g) groups.set(f.block, (g = []));
    g.push(f);
  }
  const out: BlockView[] = [];
  for (const [id, group] of groups) {
    group.sort((a, b) => a.part - b.part);
    // A block whose parts point at different targets is read per target.
    const runs: MapFragment[][] = [];
    for (const f of group) {
      const last = runs[runs.length - 1];
      const prev = last?.[last.length - 1];
      if (!last || !prev || !sameTarget(prev.target, f.target)) {
        runs.push([f]);
        continue;
      }
      const property = directiveProperty(f.role);
      if (property || directiveProperty(prev.role)) {
        // Repeat prints are independent readings. A continuation can
        // only extend the same property of the same declaration.
        const sameRole = property && f.role === prev.role;
        const repeat = prev.range[0] === f.range[0] && prev.range[1] === f.range[1];
        const raw = f.target.kind === 'markdown' ? source?.(f) : undefined;
        if (!sameRole || repeat || (raw !== undefined &&
            directiveAt(raw, property, prev.range) !== directiveAt(raw, property, f.range))) {
          runs.push([f]);
          continue;
        }
      }
      last.push(f);
    }
    runs.forEach((run, k) => {
      const key = runs.length > 1 ? `${id}#${k}` : id;
      const view = buildBlock(key, run, read, holders, newNotes, looks, fixed);
      if (fixed && view.target.kind === 'markdown' && source) {
        protectStatement(view, () => source(run[0]!), insideCallout);
      }
      const property = directiveProperty(run[0]!.role);
      if (view.target.kind === 'markdown' && property) {
        const original = source?.(run[0]!);
        const word = original !== undefined && directiveAt(original, property, view.range);
        if (word) {
          const projection = fixed && run[0]!.role === 'callout'
            ? fixedTitle(original, word, view.O, view.M) : 'literal';
          if (projection && (projection === 'literal' || !view.atoms.length)) {
            view.directive = word;
            if (projection === 'capitals') view.titleCaps = true;
          }
        }
      }
      // Keep suspect projections together for the original overlap check.
      const candidate = run.some((f) => /^(?:opener$|heading|attr:heading:)/.test(f.role ?? ''));
      const base = candidate && source?.(run[0]!);
      if (!base || (run.length > 1 && ambiguousHeading(view))) {
        out.push(view);
        return;
      }
      const fields = run.map((f) => fieldOf(f, base));
      let i = 0;
      while (i < run.length) {
        const field = fields[i];
        let end = i + 1;
        while (end < run.length && fields[end] === field) end++;
        const part = !i && end === run.length ? view
          : buildBlock(`${key}:${i}`, run.slice(i, end), read, holders, newNotes, looks, fixed);
        if (field) part.field = field;
        out.push(part);
        i = end;
      }
    });
  }
  return out;
}

/** The writer can justify the last visible line with an unowned
 *  closing break. An editor dropping it on save did not join the
 *  two words across boxes. Restore only that virtual separator. */
function closingBreak(f: MapFragment, next: MapFragment | undefined, read: ReadonlyMap<string, ReadFragment>): boolean {
  if (!next?.text || f.target.kind !== 'markdown' || f.role !== next.role || f.part + 1 !== next.part ||
      f.range[1] > next.range[0] || f.role === 'code' || f.role?.startsWith('code:') ||
      !f.text.endsWith('\n') || f.map[f.text.length - 1] !== -1 ||
      f.atoms?.some(a => a.at === f.text.length - 1)) return false;
  const right = read.get(next.id);
  return !!right && right.startPara >= 0 && right.chars.some(c => c.ch !== PARA_CHAR);
}

function buildBlock(
  id: string,
  frags: MapFragment[],
  read: ReadonlyMap<string, ReadFragment>,
  holders: boolean,
  newNotes?: ReadonlyMap<string, readonly ReadChar[]>,
  looks?: ReadonlyMap<string, readonly string[]>,
  fixed = false,
): BlockView {
  const emphasis = fixed && !looks ? new FixedEmphasis(frags.reduce((n, f) => n + f.text.length, 0)) : undefined;
  let O = '';
  const M: number[] = [];
  const OK: string[] = [];
  const atoms: BlockAtom[] = [];
  let N = '';
  let closing: [number, number][] | undefined;
  const NK: string[] = [];
  const NT: (string | undefined)[] = [];
  const NH: (string | undefined)[] = [];
  const NHeld: boolean[] = [];
  const NTracked: boolean[] = [];
  let OL: string[] | undefined = looks ? [] : undefined;
  const NL: string[] = [];
  const NNote: ({ id: string; text: string } | undefined)[] = [];
  const dels: number[] = [];
  const starts = new Map<string, number>();
  let found = 0;
  let startPara = -1;
  let endPara = -1;
  let r0 = Infinity;
  let r1 = -Infinity;
  for (let part = 0; part < frags.length; part++) {
    const f = frags[part]!;
    const base = O.length;
    O += f.text;
    for (let i = 0; i < f.text.length; i++) M.push(f.map[i] ?? -1);
    const flags = new Array<string>(f.text.length).fill('');
    const hrefs = new Array<string | undefined>(f.text.length).fill(undefined);
    for (const fm of f.formats ?? []) {
      const start = Math.max(0, fm.start);
      const end = Math.min(f.text.length, fm.end);
      if (typeof fm.sourceItalic === 'boolean' && end > start) emphasis?.written(base + start, base + end);
      for (let i = start; i < end; i++) {
        flags[i] += fm.flags;
        if (fm.href) hrefs[i] = fm.href;
      }
    }
    for (let i = 0; i < f.text.length; i++) OK.push(makeKey(flags[i]!, hrefs[i]));
    const written = looks?.get(f.id);
    if (written && written.length === f.text.length) OL?.push(...written);
    else OL = undefined;
    for (const a of f.atoms ?? []) {
      let a1 = a.at + 1;
      while (a1 < f.text.length && f.map[a1] === a.start && a.start >= 0) a1++;
      atoms.push({ a0: base + a.at, a1: base + a1, start: a.start, end: a.end, kind: a.kind, ...(a.hash ? { hash: a.hash } : {}) });
    }
    r0 = Math.min(r0, f.range[0]);
    r1 = Math.max(r1, f.range[1]);
    const got = read.get(f.id);
    starts.set(f.id, N.length);
    if (!got || got.startPara < 0) continue;
    found++;
    if (startPara < 0) startPara = got.startPara;
    endPara = got.endPara >= 0 ? got.endPara : got.startPara;
    for (const d of got.dels) dels.push(N.length + Math.max(0, d));
    // A paragraph mark at either end is the fragment's own paragraph (a
    // bookmark that ends after its paragraph), not a split.
    let c0 = 0;
    let c1 = got.chars.length;
    while (c0 < c1 && got.chars[c0]!.ch === PARA_CHAR) c0++;
    while (c1 > c0 && got.chars[c1 - 1]!.ch === PARA_CHAR) c1--;
    const chars = got.chars.slice(c0, c1);
    const closes = fixed && c1 > c0 && got.chars[c1 - 1]!.ch !== ' ' && closingBreak(f, frags[part + 1], read);
    if (closes && got.chars[c1 - 1]!.ch !== '\n') chars.push({ ch: '\n', flags: '' });
    for (const c of chars) {
      if (c.slant) emphasis?.returned(N.length, c.slant);
      N += c.ch;
      NK.push(makeKey(c.flags, c.href));
      NT.push(c.tex);
      NH.push(c.mathHash);
      NHeld.push(c.holder === true);
      NTracked.push(!!c.tracked);
      NL.push(c.look ?? '');
      const note = c.note ? newNotes?.get(c.note) : undefined;
      NNote.push(note ? { id: `w${c.note}`, text: markdownOf(note) } : undefined);
    }
    if (closes) (closing ??= []).push([O.length - 1, N.length - 1]);
  }
  const atomOf = new Int32Array(O.length).fill(-1);
  atoms.forEach((a, k) => {
    for (let i = a.a0; i < a.a1; i++) atomOf[i] = k;
  });
  return {
    id, target: frags[0]!.target, frags, O, M, OK, atomOf, atoms, N, NK, NT, NH, ...(holders ? { NHeld } : {}), NTracked, NNote, dels, starts,
    ...(closing ? { closing } : {}),
    ...(OL ? { OL, NL } : {}),
    ...(emphasis ? { emphasis } : {}),
    ...(frags[0]!.target.kind === 'markdown' && frags.every(f => f.role === 'code' || f.role?.startsWith('code:'))
      ? { listing: true as const } : {}),
    missing: found === 0, startPara, endPara, range: [r0, r1],
    ...(frags.length === 1 && read.get(frags[0]!.id)?.replaced ? { replaced: true as const } : {}),
  };
}

/**
 * An engine line break stands for the space it replaced: the formatted
 * writer maps the break -1 and leaves the space between the lines out, so
 * a synthetic '\n' whose neighbours' sources are one whitespace apart is
 * given that whitespace's offset. Deleting across the break then takes the
 * space along (no double space), and deleting the break alone joins the
 * words, as Word shows them.
 */
export function withLineSpaces(v: BlockView, base: string): void {
  const after = (i: number): number => (v.atomOf[i]! >= 0 ? v.atoms[v.atomOf[i]!]!.end : v.M[i]! + 1);
  const before = (i: number): number => (v.atomOf[i]! >= 0 ? v.atoms[v.atomOf[i]!]!.start : v.M[i]!);
  let prev = -1;
  for (let i = 0; i < v.O.length; i++) {
    if (v.M[i]! >= 0 || v.atomOf[i]! >= 0) {
      prev = i;
      continue;
    }
    if (v.O[i] !== '\n' || prev < 0) continue;
    let next = i + 1;
    while (next < v.O.length && v.M[next]! < 0 && v.atomOf[next]! < 0) next++;
    if (next >= v.O.length) break;
    const gap = after(prev);
    if (before(next) === gap + 1 && /\s/.test(base[gap] ?? '')) {
      v.M[i] = gap;
      prev = i;
    }
  }
}

/** A preview facsimile could project independent design labels onto
 *  the start of the same title (#2629). Check the original map before
 *  trying to infer any missing bookmarks or intervening spaces. A row
 *  can repeat a unit for a substitution. Two rows cannot both edit it. */
export function ambiguousHeading(v: BlockView): boolean {
  if (v.target.kind !== 'markdown' || !v.frags.some((f) => /^heading[1-6]$/.test(f.role ?? ''))) return false;
  if (v.frags.length === 1 && !v.frags[0]!.text.includes('\n')) return false;
  const owners = new Map<number, number>();
  let row = 0;
  for (const f of v.frags) {
    if (!/^heading[1-6]$/.test(f.role ?? '')) continue;
    row++;
    for (let i = 0; i < f.text.length; i++) {
      if (f.text[i] === '\n') {
        row++;
        continue;
      }
      const at = f.map[i] ?? -1;
      if (at < 0) continue;
      const owner = owners.get(at);
      if (owner !== undefined && owner !== row) return true;
      owners.set(at, row);
    }
  }
  return false;
}
