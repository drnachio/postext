import { describe, expect, it } from 'vitest';
import { AUTO_GENERATE_INITIAL, Generations, autoGenerateStep, type AutoGenerateInput, type AutoGenerateState, type AutoGenerateStep } from './autoGenerate.js';

// #2028: the PDF (or EPUB) tab opened by `#recipe=…&view=pdf` mounts on the
// book being left, writes its file, and the switch then lands. The file of
// the new book (and the PDF's conformance report) must follow without a
// manual re-render.

function drive(inputs: AutoGenerateInput[]): AutoGenerateStep[] {
  let state: AutoGenerateState = AUTO_GENERATE_INITIAL;
  return inputs.map((input) => {
    const { step, next } = autoGenerateStep(state, input);
    state = next;
    return step;
  });
}

const ready = { bookVersion: 1, storeReady: true, bookLoading: false };
const loading = { bookVersion: 1, storeReady: true, bookLoading: true };

describe('autoGenerateStep', () => {
  it('writes the first file once the store has hydrated, then waits for requests', () => {
    expect(drive([{ bookVersion: 1, storeReady: false, bookLoading: false }, ready, ready, ready])).toEqual(['none', 'generate', 'none', 'none']);
  });

  it('takes the old book down and writes the new one after a switch', () => {
    // Mounted on the book being left, a re-render while it is open, the
    // switch starting (seen once however often the tab renders), landing.
    expect(drive([ready, ready, loading, loading, ready, ready])).toEqual(['generate', 'none', 'takeDown', 'none', 'generate', 'none']);
  });

  it('replaces the file once on a local import even when the loading steps were batched', () => {
    const imported = { ...ready, bookVersion: 3 };
    expect(drive([ready, imported, imported, ready, ready])).toEqual(['generate', 'replace', 'none', 'replace', 'none']);
  });

  it('writes only the last replacement after an observed loading step', () => {
    expect(drive([ready, loading, { ...loading, bookVersion: 2 }, { ...ready, bookVersion: 3 }])).toEqual(['generate', 'takeDown', 'none', 'generate']);
  });

  it('retires the old file immediately if resources for the replacement still need to load', () => {
    const imported = { ...ready, bookVersion: 2 };
    expect(drive([ready, { ...imported, storeReady: false }, imported, imported])).toEqual(['generate', 'takeDown', 'generate', 'none']);
  });

  it('waits for a book that is opening when the tab mounts', () => {
    expect(drive([loading, ready, ready])).toEqual(['takeDown', 'generate', 'none']);
  });

  it('writes the first file again when it was stopped before it ended (the EPUB tab left and back)', () => {
    let state: AutoGenerateState = AUTO_GENERATE_INITIAL;
    state = autoGenerateStep(state, ready).next;
    // The tab's unmount stopped the first file: it is asked for again.
    state = AUTO_GENERATE_INITIAL;
    expect(autoGenerateStep(state, ready).step).toBe('generate');
  });

  it.each([true, false])('stops a late EPUB when loading was visible = %s', (visible) => {
    // The EPUB tab's generations are stopped by an AbortController.
    let state: AutoGenerateState = AUTO_GENERATE_INITIAL;
    let controller: AbortController | null = null;
    const files: string[] = [];
    const run = (input: AutoGenerateInput, book: string) => {
      const { step, next } = autoGenerateStep(state, input);
      state = next;
      if (step === 'takeDown' || step === 'replace') controller?.abort();
      if (step !== 'generate' && step !== 'replace') return null;
      const mine = new AbortController();
      controller = mine;
      return () => { if (!mine.signal.aborted) files.push(book); };
    };
    const oldRun = run(ready, 'thesis-abbreviations-and-glossary');
    if (visible) run(loading, '');
    const newRun = run({ ...ready, bookVersion: 2 }, 'thesis-deposit-pdfa');
    oldRun?.();
    newRun?.();
    expect(files).toEqual(['thesis-deposit-pdfa']);
  });

  it('waits for the boot to finish before the first file', () => {
    expect(drive([{ bookVersion: 1, storeReady: false, bookLoading: true }, ready])).toEqual(['takeDown', 'generate']);
  });
});

describe('a generation that runs across a switch', () => {
  it.each([true, false])('drops the old PDF and report when loading was visible = %s', (visible) => {
    const generations = new Generations();
    let state: AutoGenerateState = AUTO_GENERATE_INITIAL;
    const committed: string[] = [];
    const step = (input: AutoGenerateInput, book: string): (() => void) | null => {
      const out = autoGenerateStep(state, input);
      state = out.next;
      if (out.step === 'takeDown' || out.step === 'replace') generations.invalidate();
      if (out.step !== 'generate' && out.step !== 'replace') return null;
      const id = generations.begin();
      // The bytes land later: only the current generation records them.
      return () => {
        if (generations.isCurrent(id)) committed.push(book);
      };
    };

    const oldRun = step(ready, 'thesis-abbreviations-and-glossary');
    if (visible) step(loading, '');
    const newRun = step({ ...ready, bookVersion: 2 }, 'thesis-deposit-pdfa');
    // The new book's file ends first, the old one's after it.
    newRun?.();
    oldRun?.();
    expect(committed).toEqual(['thesis-deposit-pdfa']);
  });

  it('keeps only the latest of two re-renders', () => {
    const generations = new Generations();
    const first = generations.begin();
    const second = generations.begin();
    expect(generations.isCurrent(first)).toBe(false);
    expect(generations.isCurrent(second)).toBe(true);
    generations.invalidate();
    expect(generations.isCurrent(second)).toBe(false);
  });
});
