import { afterEach, describe, expect, it, vi } from 'vitest';
import { generateEphemeralId } from './ephemeral.js';
import { canTakeOut, guardTakeOut, takeOutAllowed, TakeOutRefused, watchTakeOut } from './takeOut.js';

// A proofreader's or a reader's book (ephemeral) never leaves the tab; any
// other book, and a sample, may.

describe('canTakeOut', () => {
  it('refuses an ephemeral book and allows the rest', () => {
    expect(canTakeOut(generateEphemeralId())).toBe(false);
    expect(canTakeOut('project-123')).toBe(true);
    expect(canTakeOut(null)).toBe(true);
    expect(canTakeOut(undefined)).toBe(true);
  });
});

describe('guardTakeOut', () => {
  let stop: (() => void) | null = null;
  afterEach(() => { stop?.(); stop = null; });

  it('asks about the book on screen when none is named, and says no once', () => {
    const notify = vi.fn();
    let onScreen: string | null = generateEphemeralId();
    stop = watchTakeOut({ book: () => onScreen, refused: () => 'Solo corrección.', notify });
    expect(() => guardTakeOut()).toThrow(TakeOutRefused);
    expect(() => guardTakeOut()).toThrow('Solo corrección.');
    expect(notify).toHaveBeenCalledWith('Solo corrección.');
    onScreen = 'project-1';
    expect(() => guardTakeOut()).not.toThrow();
  });

  it('asks about the book named, whatever is on screen', () => {
    stop = watchTakeOut({ book: () => 'project-1', refused: () => 'no', notify: () => undefined });
    expect(() => guardTakeOut(generateEphemeralId())).toThrow(TakeOutRefused);
    expect(() => guardTakeOut(null)).not.toThrow();
    stop();
    stop = watchTakeOut({ book: () => generateEphemeralId(), refused: () => 'no', notify: () => undefined });
    expect(() => guardTakeOut('project-2')).not.toThrow();
  });

  it('refuses with its own words when no Sandbox is watching', () => {
    expect(() => guardTakeOut(generateEphemeralId())).toThrow(/proofreading only/);
    expect(() => guardTakeOut()).not.toThrow();
  });
});

describe('takeOutAllowed', () => {
  it('answers instead of throwing', () => {
    const notify = vi.fn();
    const stop = watchTakeOut({ book: () => generateEphemeralId(), refused: () => 'no', notify });
    expect(takeOutAllowed()).toBe(false);
    expect(notify).toHaveBeenCalledWith('no');
    expect(takeOutAllowed('project-1')).toBe(true);
    stop();
  });
});
