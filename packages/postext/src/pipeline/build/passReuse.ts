// A layout that starts from the layout before (#1639): the checkpoints of
// each placement pass are kept from one build of a document to the next,
// and a pass over edited content starts from the last checkpoint taken
// before anything had read what the edit changed.
//
// A checkpoint of the pass before serves this pass only when the pass
// would have reached it in the same state. That holds when:
//
// - the two setups are equal, object by object, but for the blocks the
//   edit changed and the places in the source after it (`pairSetups`);
// - the hints of the two passes are equal (they are part of the setup
//   compared);
// - nothing placed before the checkpoint had read a changed block (the
//   tape counts the highest block read, `PassTape.counting`);
// - fonts and the maths engine are as they were.
//
// Anything else, and the pass is placed from its first block, as without
// tapes. A pass that starts from a checkpoint and then writes to a page
// the checkpoint had closed is placed again from its first block too
// (`ClosedPageWrite`).

import { measurementGeneration } from '../../measure/canvas.js';
import { isMathReady } from '../../math/index.js';
import { ALL_OF_IT, ClosedPageWrite, type PassTape, type TapeImage, type TapeTaken } from './passTape.js';
import { carryMarks, frontPages, hadMarks, makeMoves, markMade, moveSourcePlaces, movesWait, unfrozenCopy, type WaitingMoves } from './passMade.js';
import { objectsOf, tapeRejoins, type DocBlocks } from './passRejoin.js';
import { Renumbering, canRenumber, changedBlockEntries, differsRenumbered, putChangedBlockEntries, renumberCopy, renumberMade, type Renumber } from './passRenumber.js';
import { Names, hintKeyAfter, pairSetups, sameHintReads } from './passSetups.js';
import type { Checkpoint, LayoutTapes, Listed, PassRecord, Tapes } from './passTapes.js';

export * from './passTapes.js';

/** A checkpoint is taken when this many pages have opened since the last. */
const PAGES_BETWEEN_CHECKPOINTS = 4;

type Document = Listed;

/** The page a block is on, as blocks and pages say it. */
const pageOf = (value: object): unknown => (value as { pageIndex?: unknown }).pageIndex;
const indexOf = (page: object): unknown => (page as { index?: unknown }).index;

/** The check of the rejoins (`check-edits --verify`): a pass that could
 *  rejoin the one before goes on placing instead, and what it ends with is
 *  compared with what it would have taken. What differs is noted here. */
const verifying = (): { failures: string[]; verified: number } | undefined => (globalThis as { __postextVerifyRejoin?: { failures: string[]; verified: number } }).__postextVerifyRejoin;

const environment = (): string => `${measurementGeneration()}|${isMathReady() ? 1 : 0}`;

/** What a pass hands over to be recorded. */
export interface PassRecordingInput {
  /** The setup, as objects of named members (see {@link pairSetups}). */
  roots: Record<string, unknown>;
  /** The text the content blocks were read from. */
  body: string;
  blocks: readonly { sourceStart: number; sourceEnd: number }[];
  doc: { pages: unknown[] };
  /** The document numbers its lines in the margin. */
  numbersLines: boolean;
  /** Where the text starts in the source the places count from. */
  bodyOffset: number;
  /** The number the next block the pass makes is to take. */
  idCounter: () => number;
}

/** Whether the steps after the placing make, of a page of `doc`, only
 *  what stays on the page. Line numbers in the margin, composed pages and
 *  comics also leave records and warnings with the document (numbers that
 *  overlap, a folio a page lost): such a document's pages are all made
 *  again, so that those are too. */
function pagesStandAlone(input: PassRecordingInput, pages: readonly unknown[] = input.doc.pages): boolean {
  if (input.numbersLines) return false;
  return !pages.some((page) => (page as { composed?: unknown }).composed !== undefined || (page as { comic?: unknown }).comic !== undefined);
}

/** One pass of a build with tapes: where it starts, and the checkpoints
 *  it leaves. */
export class PassRecording {
  private readonly record: PassRecord;
  private readonly from: Checkpoint | undefined;
  private readonly adopted: Checkpoint[] = [];
  /** Where the edit starts in the source, and by how much it moves what
   *  follows (0: nothing moves). */
  private editAt = 0;
  private editDelta = 0;
  /** The edit changed the number of content blocks: which, and by how
   *  many (`Pairing`). */
  private renumbered = false;
  private blocks = { cut: 0, tail: 0, shift: 0 };
  /** Under the check of the rejoins: what the pass would have taken. */
  private verify: { image: TapeImage; pages: number; blockIdx: number; renumber: Renumber | undefined } | undefined;
  /** The checkpoints of the pass before that this pass may rejoin, by
   *  their block; and where it did: the pages and blocks it had then. */
  private rejoins: Map<number, Checkpoint> | undefined;
  /** The setup of this pass is that of the pass before, but for the edit. */
  private paired = false;
  /** `blocks`: how long its list of blocks was; from `aligned` on the list
   *  is the pass before's, `offset` places further on than there. */
  private rejoined: { pages: number; blocks: number; aligned: number; offset: number; renumber?: Renumber } | undefined;
  private readonly before: PassRecord | undefined;
  private lastPages = 0;
  /** The pages the checkpoint the pass started from held before the one
   *  it was filling. */
  private startPages = 0;

  constructor(
    private readonly tapes: LayoutTapes,
    private readonly ordinal: number,
    private readonly tape: PassTape,
    private readonly input: PassRecordingInput,
  ) {
    const t = tapes as Tapes;
    const paired = t.previous[ordinal];
    const unmarked = paired !== undefined && t.marksOnly && !paired.finished?.made.pages.every(hadMarks);
    const before = unmarked ? undefined : paired;
    this.before = before;
    // Comparing and naming the setup reads every block: not reads of the
    // layout.
    tape.countsReads = false;
    const tracks = (value: object): boolean => tape.tracks(value);
    let names: Names | undefined;
    let reason = before ? '' : unmarked ? 'the pass before never had its marks' : 'no pass before';
    if (before) {
      const pairing = before.environment !== environment() ? 'fonts or engines changed' : pairSetups(before, input.roots, input.body, tracks);
      if (typeof pairing === 'string') reason = pairing;
      else {
        // The first block the edit reaches: the first that ends at or
        // after the first place that differs. Every block that changed
        // must be at or after it.
        let first = before.blocks.length;
        if (pairing.at < Math.max(before.body.length, input.body.length)) {
          first = before.blocks.findIndex((b) => b.sourceEnd >= pairing.at);
          if (first < 0) first = before.blocks.length;
        }
        if (pairing.changed.some((i) => i < first) || (pairing.shift !== 0 && pairing.cut < first)) reason = 'a block before the edit changed';
        else {
          this.editAt = pairing.at + input.bodyOffset;
          this.editDelta = pairing.delta;
          this.renumbered = pairing.shift !== 0;
          this.blocks = { cut: pairing.cut, tail: pairing.tail, shift: pairing.shift };
          const { same: hintsSame, last: hintsDiffer } = sameHintReads(before, input.roots.hints as Record<string, unknown>, pairing);
          names = before.names;
          names.succeed(pairing.pairs);
          for (let i = before.checkpoints.length - 1; i >= 0; i--) {
            const c = before.checkpoints[i]!;
            if (c.image.opaque || c.renumbered || c.readUpTo >= first || c.blockIdx > first || c.hintReads > hintsSame) continue;
            if (c.carried && !this.allStand(c, before)) continue;
            this.from = c;
            this.adopted = before.checkpoints.slice(0, i + 1);
            break;
          }
          // Where this pass may rejoin the one before: at its checkpoints
          // past every block the edit changed, when every hint that pass
          // read is answered the same now and its pages stand alone.
          const last = Math.max(first, ...pairing.changed);
          // (A pass that starts from its first block, the edit being before
          // its first checkpoint, may rejoin all the same.)
          this.paired = true;
          {
            // A block more or fewer (#1813): every block after the edit
            // has another number, and with it every block of the pages
            // after it. The pass rejoins the one before where the two are
            // in the same state once those numbers are read as they are
            // now (#1824).
            const whyNot = !before.end || !before.finished ? 'the pass before left no end'
              : before.end.opaque ? 'the end of the pass before cannot be read by another pass'
                : hintsDiffer === Infinity ? 'the hints differ'
                  : !pagesStandAlone(input, before.finished.made.pages) ? 'the pages do not stand alone' : '';
            if (!whyNot) this.rejoins = new Map(before.checkpoints.filter((c) => c.blockIdx > last && (pairing.shift === 0 || c.blockIdx >= pairing.tail) && c.hintReads > hintsDiffer && !c.image.opaque).map((c) => [c.blockIdx + pairing.shift, c]));
            t.stats.apartAt[ordinal] = whyNot || (this.rejoins!.size === 0 ? 'the pass before left no checkpoint after the edit' : undefined);
          }
          if (!this.from) {
            reason = before.checkpoints.length === 0 ? 'the pass before left no checkpoint'
              : before.checkpoints.every((c) => c.hintReads > hintsSame) ? `the hints differ from read ${hintsSame} on (${String(before.hintReads[hintsSame]?.[0])})`
                : 'no checkpoint before the edit';
          }
        }
      }
    }
    names ??= new Names();
    tape.names = names;
    tape.atoms(input.roots);
    this.record = {
      roots: input.roots, blocks: input.blocks, body: input.body, environment: environment(), tracks, names, checkpoints: [], hintReads: tape.hintReads, idAt: [],
      freeze: (values) => tape.close(values),
    };
    t.stats.reasons[ordinal] = reason;
    t.stats.startedAt[ordinal] = 0;
    tape.countsReads = true;
  }

  /** Put the pass where it starts: at its first block (0), or at the
   *  block of the checkpoint it takes up. */
  start(): number {
    const from = this.from;
    if (!from) return 0;
    this.tape.putBack(from.image);
    this.startPages = this.input.doc.pages.length - 1;
    // The pages the checkpoint holds by reference are closed: a write to
    // one throws, and the pass is placed again from its first block.
    this.tape.close(this.input.doc.pages.slice(0, -1));
    this.tape.readUpTo = from.readUpTo;
    // The reads the checkpoint stands on, then this pass's own. After an
    // edit that made a block or took one, a read that named a block after
    // it is kept as this pass would have asked it (#1824).
    let stood = this.before!.hintReads.slice(0, from.hintReads);
    if (this.blocks.shift !== 0) {
      const r = { ...this.blocks, idCut: 0, idTail: 0, idShift: 0 };
      stood = stood.map(([member, key]) => [member, key === ALL_OF_IT ? key : hintKeyAfter(member, key, r)]);
    }
    this.tape.hintReads.splice(0, Infinity, ...stood);
    this.record.checkpoints = this.adopted;
    this.record.idAt = this.before!.idAt.slice(0, from.blockIdx);
    this.lastPages = this.input.doc.pages.length;
    (this.tapes as Tapes).stats.startedAt[this.ordinal] = from.blockIdx;
    return from.blockIdx;
  }

  /** Whether every page the carried checkpoint `c` holds before the one
   *  it was filling stands from the pass `before`. */
  private allStand(c: Checkpoint, before: PassRecord): boolean {
    const pages = (c.image.bindings.get('pass.doc') as { pages?: object[] } | undefined)?.pages;
    if (!pages || !before.finished || !pagesStandAlone(this.input, before.finished.made.pages)) return false;
    const { kept, moved } = frontPages(before.finished, pages, this.editAt, this.editDelta, this.renumbered);
    return kept.length + moved.length === pages.length - 1;
  }

  /** The pass is about to place block `blockIdx`. True when it need not:
   *  it has rejoined the pass before it, and its tape is now as that pass
   *  left its own. */
  atBlock(blockIdx: number): boolean {
    this.record.idAt[blockIdx] = this.input.idCounter();
    const candidate = this.rejoins?.get(blockIdx);
    if (candidate && this.rejoin(candidate, blockIdx)) return true;
    this.checkpoint(blockIdx);
    return false;
  }

  /** How the numbers of the pass before are read at its checkpoint `c`,
   *  where this pass is at `blockIdx`: or why they cannot be. */
  private renumberAt(c: Checkpoint, blockIdx: number): Renumber | string {
    const { cut, tail, shift } = this.blocks;
    const was = this.before!.idAt;
    const now = this.record.idAt;
    const idShift = now[blockIdx]! - (was[c.blockIdx] ?? NaN);
    if (!Number.isInteger(idShift)) return 'the pass before did not count the blocks it made';
    // From the first block after the edit to here, each block was come to
    // with the same number of blocks made more (or fewer).
    for (let b = tail; b < c.blockIdx; b++) {
      const before = was[b];
      if (before === undefined ? now[b + shift] !== undefined : now[b + shift] !== before + idShift) return `the blocks made differ from block ${b + shift} on`;
    }
    // The blocks made before the pass came to the edit keep their names,
    // those made after it are `idShift` further on.
    let first = Math.min(cut, was.length - 1);
    while (first > 0 && was[first] === undefined) first--;
    if (was[first] === undefined || now[first] !== was[first]) return 'the blocks made before the edit differ';
    let last = tail;
    while (last < c.blockIdx && was[last] === undefined) last++;
    return { cut, tail, shift, idCut: was[first]!, idTail: was[last]!, idShift };
  }

  /** Try to rejoin the pass before at its checkpoint `c`. */
  private rejoin(c: Checkpoint, blockIdx: number): boolean {
    const doc = this.input.doc as Document;
    const old = this.before!;
    const stats = (this.tapes as Tapes).stats;
    const shift = this.blocks.shift;
    let renumber: Renumbering | undefined;
    const lists: DocBlocks = { live: doc.blocks.length, old: doc.blocks.length, tail: 0 };
    if (shift !== 0) {
      const r = this.renumberAt(c, blockIdx);
      if (typeof r === 'string') {
        stats.apartAt[this.ordinal] = `block ${blockIdx}: ${r}`;
        return false;
      }
      renumber = new Renumbering(r);
    }
    this.tape.close(doc.pages.slice(0, -1));
    const closed = tapeRejoins(this.tape, c.image, this.editAt, this.editDelta, renumber, lists, { live: blockIdx, old: c.blockIdx });
    if (typeof closed === 'string') {
      stats.apartAt[this.ordinal] = `block ${blockIdx}: ${closed}`;
      return false;
    }
    // The closed objects of the pages the edit changed: the end of the
    // pass before must hold none that nothing here stands for.
    const pages = doc.pages.length - 1;
    const changed = old.finished!.placed.pages.slice(0, pages).filter((page, i) => page !== doc.pages[i]);
    const gone = objectsOf(changed);
    for (const object of closed.keys()) gone.delete(object);
    const blocks = doc.blocks.length;
    const aligned = renumber ? lists.live - lists.tail : blocks;
    const offset = renumber ? lists.live - lists.old : 0;
    const taken: TapeTaken = {
      stands: closed, gone, at: this.editAt, delta: this.editDelta,
      ...(renumber ? { renumber, docBlocks: { head: doc.blocks.slice(0, aligned), from: lists.old - lists.tail } } : {}),
    };
    // The hints the pass before read from here on, asked as this pass
    // would ask them; and what it made of the pages after this block,
    // which must hold no number of a block the edit changed.
    let reads = old.hintReads.slice(c.hintReads);
    if (renumber) {
      const r = renumber.r;
      reads = reads.map(([member, key]) => [member, key === ALL_OF_IT ? key : hintKeyAfter(member, key, r)]);
      const made = old.finished!;
      if (reads.some(([, key]) => key === undefined) || !canRenumber(made.made.pages.slice(pages), r) || !canRenumber(made.doc.blocks.slice(lists.old - lists.tail), r)) {
        stats.apartAt[this.ordinal] = `block ${blockIdx}: the pages after it name a block the edit changed`;
        return false;
      }
    }
    // What this pass keeps of the blocks the edit changed stays its own.
    const own = renumber ? changedBlockEntries(this.tape.parts().bindings, renumber.r) : [];
    const check = verifying();
    if (check) {
      // The check: the pass goes on, and is compared at its end with what
      // it would have taken here.
      const image = this.tape.translate(old.end!, taken);
      if (image) {
        putChangedBlockEntries(image.bindings, own);
        this.verify = { image, pages, blockIdx, renumber: renumber?.r };
      }
      this.rejoins = undefined;
      return false;
    }
    const here: Checkpoint = { blockIdx, readUpTo: this.tape.readUpTo, hintReads: this.tape.hintReads.length, image: this.tape.record(), ...(this.from?.carried ? { carried: true } : {}) };
    try {
      this.tape.putBack(old.end!, taken);
    } catch (error) {
      if (!(error instanceof ClosedPageWrite)) throw error;
      stats.apartAt[this.ordinal] = `block ${blockIdx}: ${error.message}`;
      return false;
    }
    putChangedBlockEntries(this.tape.parts().bindings, own);
    // The checkpoint the next build may rejoin at, those the pass before
    // took after it (a pass after an edit further on may rejoin there,
    // #1650), and the hints the pass before read from here on.
    this.record.checkpoints.push(here);
    for (const later of old.checkpoints) {
      if (later.blockIdx <= c.blockIdx || later.image.opaque) continue;
      const image = this.tape.translate(later.image, taken);
      if (image) {
        putChangedBlockEntries(image.bindings, own);
        this.record.checkpoints.push({
          blockIdx: later.blockIdx + shift, readUpTo: later.readUpTo + shift, hintReads: here.hintReads + later.hintReads - c.hintReads, image, carried: true,
          ...(renumber || later.renumbered ? { renumbered: true } : {}),
        });
      }
    }
    this.tape.hintReads.push(...reads);
    const idShift = renumber?.r.idShift ?? 0;
    for (let b = c.blockIdx; b < old.idAt.length; b++) if (old.idAt[b] !== undefined) this.record.idAt[b + shift] = old.idAt[b]! + idShift;
    this.rejoined = { pages, blocks, aligned, offset, ...(renumber ? { renumber: renumber.r } : {}) };
    stats.rejoinedAt[this.ordinal] = blockIdx;
    return true;
  }

  /** The check of the rejoins: the pass placed its last block, and is
   *  compared with what it would have taken where it could rejoin. */
  private verifyEnd(doc: Document): void {
    const check = verifying();
    const { image, pages, blockIdx, renumber } = this.verify!;
    if (!check) return;
    check.verified++;
    const old = this.before!.finished!;
    const note = (what: string): void => { check.failures.push(`pass ${this.ordinal}, could rejoin at block ${blockIdx}${renumber ? ` (blocks ${renumber.cut} to ${renumber.tail} changed, ${renumber.shift} more)` : ''}: ${what}`); };
    // (At its end a pass has no block left to place: every gap is spent.)
    const end = tapeRejoins(this.tape, image, 0, 0, undefined, undefined, { live: Infinity, old: Infinity });
    if (typeof end === 'string') note(`the end of the tape differs at ${end}`);
    if (doc.pages.length !== old.placed.pages.length) return note(`${doc.pages.length} pages, the pass before ${old.placed.pages.length}`);
    const kept = this.tape.parts().kept;
    for (let i = pages; i < doc.pages.length; i++) {
      const differs = differsRenumbered(doc.pages[i], old.placed.pages[i], renumber, this.editAt, this.editDelta, (value) => kept.has(value));
      if (differs) return note(`page ${i + 1} differs at ${differs}`);
    }
  }

  private checkpoint(blockIdx: number): void {
    const pages = this.input.doc.pages.length;
    if (pages < this.lastPages + PAGES_BETWEEN_CHECKPOINTS) return;
    this.lastPages = pages;
    this.tape.close(this.input.doc.pages.slice(0, -1));
    // A pass that started from a carried checkpoint holds that pass's
    // pages before it, as placed: so do the checkpoints it leaves (#1813).
    this.record.checkpoints.push({ blockIdx, readUpTo: this.tape.readUpTo, hintReads: this.tape.hintReads.length, image: this.tape.record(), ...(this.from?.carried ? { carried: true } : {}) });
  }

  /**
   * The pass has placed its blocks; what follows sets things on its pages
   * (notes at the column feet, page labels, running heads, line frames).
   * The pages the pass took from its checkpoint are the pages the pass
   * before placed: what the build before made of them stands, frozen, and
   * the steps that follow leave a frozen page alone. The other pages are
   * opened (`PassTape.open`). Kept only while the document has as many
   * pages as it had: a page's foot may print their number.
   */
  done(): void {
    const doc = this.input.doc as Document;
    // Every page is closed, the last too: the end of the pass holds them
    // as they are, for a pass of the next build that rejoins this one.
    this.tape.close(doc.pages);
    this.record.end = this.tape.record();
    if (this.verify) this.verifyEnd(doc);
    const placed: Listed = { pages: [...doc.pages], blocks: [...doc.blocks] };
    const old = this.paired ? this.before?.finished : undefined;
    const usable = old !== undefined && old.placed.pages.length === placed.pages.length && pagesStandAlone(this.input);
    const renumber = this.rejoined?.renumber;
    if (renumber && !usable) throw new ClosedPageWrite('A pass that rejoined across a change of block numbers cannot take the pages after it');
    /** Where the block at `j` of this pass's list stood in the pass before's. */
    const oldAt = (j: number): number => (this.rejoined && j >= this.rejoined.aligned ? j - this.rejoined.offset : j);
    const stands = new Map<object, object>();
    // The pages this pass takes from the one before, and the moves that
    // pass left waiting on its own: they go on waiting when the same
    // pages are taken again (a letter typed after another), and are made
    // now otherwise, before anything reads those pages.
    const takes: object[] = [];
    let moves = old?.moves;
    const owedBefore = new Set<object>(moves?.objects);
    // The pages before the edit that stand from the pass before.
    const { kept: keptBefore, moved: frontMoved } = usable ? frontPages(old, placed.pages, this.editAt, this.editDelta, this.renumbered) : { kept: [], moved: [] };
    const kept = keptBefore.length + frontMoved.length;
    // A pass that started from a checkpoint carried from the build before
    // holds that build's pages as placed, their places not moved: each of
    // them must stand for what was made of it.
    if (this.from?.carried && kept < this.startPages) throw new ClosedPageWrite('A pass started from a carried checkpoint left a page before it that does not stand');
    for (const i of frontMoved) takes.push(old!.made.pages[i]!);
    // A page before the edit that stands with its places moved is, as
    // placed, a page of the build before: the checkpoints that hold it are
    // carried from now on.
    if (frontMoved.length > 0) this.record.checkpoints = this.record.checkpoints.map((c) => (c.carried ? c : { ...c, carried: true }));
    if (usable && this.rejoined) {
      for (let i = this.rejoined.pages; i < placed.pages.length; i++) if (placed.pages[i] === old.placed.pages[i]) takes.push(old.made.pages[i]!);
    }
    // The same pages: taken from the same page on. A page that was taken
    // and is now kept must have its moves made to be kept.
    if (moves && (moves.list.length >= 8 || old!.movesFrom !== this.rejoined?.pages || takes.some((page) => !owedBefore.has(page) || Object.isFrozen(page)) || keptBefore.some((i) => owedBefore.has(old!.made.pages[i]!)))) {
      makeMoves(moves);
      moves = undefined;
    }
    const keptPages = new Set<unknown>();
    for (const i of keptBefore) {
      stands.set(placed.pages[i]!, old!.made.pages[i]!);
      keptPages.add(indexOf(placed.pages[i]!));
    }
    // The pages after the block where the pass rejoined the one before
    // are that pass's pages: what was made of them stands too, its places
    // in the source moved by the edit, in place. A page an earlier build
    // froze (it was before that build's edit) gives way to a copy first.
    const at = this.editAt;
    const delta = this.editDelta;
    const moved = new Set<object>();
    const copies = new Map<object, object>();
    const owed: object[] = [];
    const taken = (made: object): object => {
      let page = copies.get(made) ?? made;
      if (Object.isFrozen(page)) {
        page = unfrozenCopy(made, copies);
        carryMarks(made, page);
      }
      owed.push(page);
      markMade(page);
      return page;
    };
    const takenPages = new Set<unknown>();
    const movedPages = new Set<unknown>();
    for (const i of frontMoved) {
      stands.set(placed.pages[i]!, taken(old!.made.pages[i]!));
      movedPages.add(indexOf(placed.pages[i]!));
    }
    if (usable && this.rejoined) {
      for (let i = this.rejoined.pages; i < placed.pages.length; i++) {
        if (placed.pages[i] !== old.placed.pages[i]) continue;
        stands.set(placed.pages[i]!, taken(old.made.pages[i]!));
        takenPages.add(indexOf(placed.pages[i]!));
      }
    }
    // Their blocks, by their place in the list. A block of the pass before
    // that no page stands for keeps its place: its copy is moved below.
    const frozen: object[] = [];
    const stale: number[] = [];
    if (old) {
      for (let j = 0; j < placed.blocks.length; j++) {
        const block = placed.blocks[j]!;
        const o = oldAt(j);
        const same = block === old.placed.blocks[o];
        if (same && keptPages.has(pageOf(block))) {
          stands.set(block, old.made.blocks[o]!);
          frozen.push(old.made.blocks[o]!);
        } else if (same && (takenPages.has(pageOf(block)) || movedPages.has(pageOf(block)))) {
          stands.set(block, taken(old.made.blocks[o]!));
        } else if (this.rejoined && j >= this.rejoined.blocks && Object.isFrozen(block)) {
          stale.push(j);
        }
      }
    }
    // What the finish before added to the list (the notes at the columns'
    // feet) comes after the blocks placed, page after page: for the pages
    // kept, before what this finish adds; for the pages taken, after it.
    const added = old ? old.doc.blocks.slice(old.placed.blocks.length) : [];
    const before = added.filter((b) => keptPages.has(pageOf(b)) || movedPages.has(pageOf(b))).map((b) => (movedPages.has(pageOf(b)) ? taken(b) : b));
    const after = added.filter((b) => takenPages.has(pageOf(b))).map(taken);
    if (kept > 0) this.before!.freeze([...keptBefore.map((i) => old!.made.pages[i]!), ...frozen, ...before.filter((b) => keptPages.has(pageOf(b)))]);
    // After an edit that made a block or took one, the pages taken name
    // their blocks by the numbers they had: they are given those of now
    // before anything reads them (the search reads the pages of each pass).
    if (renumber && owed.length > 0) (this.tapes as Tapes).renumbered.push(renumberMade(owed, renumber));
    this.tape.open(stands.size > 0 ? stands : undefined);
    const renumbered = new Set<object>();
    for (const j of stale) {
      moveSourcePlaces(doc.blocks[j], at, delta, moved);
      if (renumber) renumberCopy(doc.blocks[j], renumber, renumbered);
    }
    for (const block of before) doc.blocks.push(block);
    if (after.length > 0) this.tape.afterFinish = () => { for (const block of after) doc.blocks.push(block); };
    // The move this edit owes the pages taken waits with the others.
    const waits: WaitingMoves | undefined = owed.length > 0 && delta !== 0
      ? { objects: owed, list: [...(moves?.list ?? []), { at, delta }] }
      : owed.length > 0 && moves && moves.list.length > 0 ? { objects: owed, list: moves.list } : undefined;
    // Under the guard of the checks (`__postextGuardTaken`), the pages
    // taken are moved now and frozen: a step after the placing that is not
    // taught to leave a made page alone then throws, as it does on a page
    // kept before the edit, instead of setting it twice unseen.
    if ((globalThis as { __postextGuardTaken?: boolean }).__postextGuardTaken && owed.length > 0) {
      if (waits) makeMoves(waits);
      this.before!.freeze(owed);
    } else if (waits) movesWait(waits);
    this.record.finished = {
      placed, made: { pages: [...doc.pages], blocks: doc.blocks.slice(0, placed.blocks.length) }, doc,
      lastPlace: old ? old.lastPlace.slice(0, kept).map((last, i) => (frontMoved.includes(i) ? undefined : last)) : [],
      ...(waits ? { moves: waits, movesFrom: this.rejoined?.pages } : {}),
    };
    const t = this.tapes as Tapes;
    t.stats.pagesKept[this.ordinal] = kept;
    t.stats.pagesTaken[this.ordinal] = takenPages.size;
    t.current[this.ordinal] = this.record;
  }
}

export { ClosedPageWrite };
