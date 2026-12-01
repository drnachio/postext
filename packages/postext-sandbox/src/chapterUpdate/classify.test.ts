import { describe, expect, it } from 'vitest';
import { chapter } from '../webmcp/tools/testHarness.js';
import { chapterHash } from './chapterHash.js';
import { bookHashesOf, changeCounts, changeOf, classifyChange, preselectTargets, proposesReplacing, type BookHashes } from './classify.js';
import type { UpdateTarget } from './chapterUpdate.js';

// What an update proposes for each chapter, by the contract's table:
// changed outside? (incoming ≠ base) × changed here? (current ≠ base).

describe('classifyChange', () => {
  it('changed neither side: the same, left out', () => {
    expect(classifyChange({ incoming: 'B', current: 'B', base: 'B' })).toBe('same');
  });
  it('changed here only: nothing new comes, left out', () => {
    expect(classifyChange({ incoming: 'B', current: 'H', base: 'B' })).toBe('here');
  });
  it('changed outside only: replaced', () => {
    expect(classifyChange({ incoming: 'O', current: 'B', base: 'B' })).toBe('outside');
  });
  it('changed on both sides: a clash, left out', () => {
    expect(classifyChange({ incoming: 'O', current: 'H', base: 'B' })).toBe('clash');
  });
  it('changed on both sides to the same text: the same', () => {
    expect(classifyChange({ incoming: 'X', current: 'X', base: 'B' })).toBe('same');
  });
  it('no base: the texts compared, as before', () => {
    expect(classifyChange({ incoming: 'X', current: 'X' })).toBe('same');
    expect(classifyChange({ incoming: 'O', current: 'H' })).toBe('nobase');
    expect(classifyChange({ incoming: 'O', current: 'H', base: '' })).toBe('nobase');
  });
  it('proposes replacing only what changed outside, has no base, or is new', () => {
    expect((['same', 'outside', 'here', 'clash', 'nobase', 'new'] as const).filter(proposesReplacing)).toEqual(['outside', 'nobase', 'new']);
  });
});

describe('against a book', () => {
  const book: BookHashes = {
    current: new Map([['a', 'A0'], ['b', 'B1'], ['c', 'C1'], ['d', 'D1'], ['e', 'E1']]),
    base: new Map([['a', 'A0'], ['b', 'B0'], ['c', 'C0'], ['d', 'D1']]),
  };
  const to = (id: string): UpdateTarget => ({ kind: 'chapter', id });
  const paired: UpdateTarget[] = [to('a'), to('b'), to('c'), to('d'), to('e'), { kind: 'append' }];
  //                         same  here  clash outside nobase new
  const incoming = ['A0', 'B0', 'C2', 'D2', 'E2', 'N'];

  it('leaves out the same, the changed-here and the clashes; keeps the rest where they were paired', () => {
    expect(preselectTargets(paired, incoming, book)).toEqual([
      { kind: 'skip' }, { kind: 'skip' }, { kind: 'skip' }, to('d'), to('e'), { kind: 'append' },
    ]);
  });

  it('judges a skipped row by the chapter it was paired with, and a row sent elsewhere by that chapter', () => {
    expect(changeOf({ kind: 'skip' }, to('c'), 'C2', book)).toBe('clash');
    expect(changeOf(to('c'), to('c'), 'C2', book)).toBe('clash');
    expect(changeOf(to('d'), to('c'), 'C2', book)).toBe('outside');
    expect(changeOf({ kind: 'skip' }, { kind: 'skip' }, 'C2', book)).toBeNull();
    expect(changeOf(to('gone'), to('gone'), 'C2', book)).toBeNull();
  });

  it('counts the rows with something new and the clashes among them', () => {
    const changes = paired.map((t, i) => changeOf(t, t, incoming[i]!, book));
    expect(changes).toEqual(['same', 'here', 'clash', 'outside', 'nobase', 'new']);
    expect(changeCounts(changes)).toEqual({ changed: 4, total: 6, clashes: 1 });
  });

  it('fingerprints the chapter on screen as its editor holds it, and keeps the bases the book has', async () => {
    const hashes = await bookHashesOf({
      chapters: [{ ...chapter('a', 'A', 'old'), baseHash: 'base-a' }, chapter('b', 'B', 'text b')],
      activeChapterId: 'a',
      markdown: 'typed',
    });
    expect(hashes.current.get('a')).toBe(await chapterHash('typed'));
    expect(hashes.current.get('b')).toBe(await chapterHash('text b'));
    expect([...hashes.base]).toEqual([['a', 'base-a']]);
  });
});

describe('a source that sent the same text again', () => {
  it('brings nothing new, even when the book moved on since its base', () => {
    // A correction made here and saved moved the base; the source's text
    // is the one it sent before, so the book's correction stays.
    expect(classifyChange({ incoming: 'src', current: 'fixed', base: 'fixed', steady: true })).toBe('here');
    expect(classifyChange({ incoming: 'src', current: 'src', base: 'fixed', steady: true })).toBe('same');
    expect(proposesReplacing('here')).toBe(false);
  });
});
