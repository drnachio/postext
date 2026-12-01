import { describe, expect, it, vi } from 'vitest';
import type { ServerLink } from './connection.js';
import { linkNotice, newerRevision, showsUnsaved, sinceRevision, warnsOnUnload, watchRevision, type RevisionWatchDeps } from './revisionNotice.js';

// A linked book hears when the server goes past its revision, and says
// when it was changed here and not saved.

const link = (role: ServerLink['role'], readOnly = false): ServerLink => ({
  url: 'http://localhost:8751', projectId: 'p1', projectName: 'Libro', revision: 1, role, locale: 'es', files: {}, ...(readOnly ? { readOnly } : {}),
});

describe('newerRevision', () => {
  it('is the server’s only when it is past the one opened', () => {
    expect(newerRevision(1, 2)).toBe(2);
    expect(newerRevision(2, 2)).toBeNull();
    expect(newerRevision(3, 2)).toBeNull();
    expect(newerRevision(1, null)).toBeNull();
    expect(newerRevision(1, undefined)).toBeNull();
  });
});

describe('sinceRevision', () => {
  it('agrees only with a fresh fingerprint equal to the link’s', () => {
    expect(sinceRevision('a', 'a', true)).toBe('same');
    expect(sinceRevision('a', 'a', false)).toBe('pending');
    expect(sinceRevision('a', 'b', true)).toBe('changed');
  });

  it('keeps a change while the book is fingerprinted again', () => {
    expect(sinceRevision('a', 'b', false)).toBe('changed');
  });

  it('waits for a book just opened, and counts a link with no fingerprint as changed', () => {
    expect(sinceRevision(null, 'a', true)).toBe('pending');
    expect(sinceRevision('a', null, false)).toBe('pending');
    expect(sinceRevision(undefined, null, false)).toBe('changed');
  });
});

describe('linkNotice', () => {
  it('says nothing until the server is past the book', () => {
    expect(linkNotice(link('correccion'), 1, 'same')).toEqual({ kind: 'none' });
    expect(linkNotice(link('jefe'), null, 'changed')).toEqual({ kind: 'none' });
    expect(linkNotice(null, 5, 'same')).toEqual({ kind: 'none' });
  });

  it('offers the proofreader and the reader the new version', () => {
    expect(linkNotice(link('correccion'), 2, 'pending')).toEqual({ kind: 'newVersion', revision: 2 });
    expect(linkNotice(link('lectura'), 3, 'same')).toEqual({ kind: 'newVersion', revision: 3 });
  });

  it('tells whoever saves, discreetly, or of the conflict when there are changes', () => {
    expect(linkNotice(link('jefe'), 2, 'same')).toEqual({ kind: 'serverAhead', revision: 2 });
    expect(linkNotice(link('diseno'), 2, 'pending')).toEqual({ kind: 'serverAhead', revision: 2 });
    expect(linkNotice(link('diseno'), 2, 'changed')).toEqual({ kind: 'serverAheadConflict', revision: 2 });
  });

  it('tells an earlier revision opened to look at, never of a conflict', () => {
    expect(linkNotice(link('correccion', true), 2, 'changed')).toEqual({ kind: 'serverAhead', revision: 2 });
    expect(linkNotice(link('jefe', true), 2, 'changed')).toEqual({ kind: 'serverAhead', revision: 2 });
  });
});

describe('showsUnsaved and warnsOnUnload', () => {
  it('are for a book this person saves, changed since its revision', () => {
    for (const f of [showsUnsaved, warnsOnUnload]) {
      expect(f(link('jefe'), 'changed')).toBe(true);
      expect(f(link('diseno'), 'changed')).toBe(true);
      expect(f(link('diseno'), 'same')).toBe(false);
      expect(f(link('diseno'), 'pending')).toBe(false);
      expect(f(link('correccion'), 'changed')).toBe(false);
      expect(f(link('jefe', true), 'changed')).toBe(false);
      expect(f(null, 'changed')).toBe(false);
    }
  });
});

describe('watchRevision', () => {
  const setup = (answers: (() => Promise<number | null>)[]) => {
    let visible = true;
    let listener: (() => void) | null = null;
    const intervals: { fn: () => void; ms: number; live: boolean }[] = [];
    const seen: number[] = [];
    const fetchRevision = vi.fn(() => (answers.shift() ?? (() => Promise.resolve(null)))());
    const deps: RevisionWatchDeps = {
      fetchRevision,
      onRevision: (r) => seen.push(r),
      visible: () => visible,
      onVisibility: (l) => {
        listener = l;
        return () => { listener = null; };
      },
      setInterval: (fn, ms) => {
        const h = { fn, ms, live: true };
        intervals.push(h);
        return h;
      },
      clearInterval: (h) => { (h as { live: boolean }).live = false; },
    };
    const live = () => intervals.filter((i) => i.live);
    const show = (v: boolean) => { visible = v; listener?.(); };
    return { deps, seen, fetchRevision, live, show, hasListener: () => listener !== null };
  };
  const flush = () => new Promise((r) => setTimeout(r, 0));

  it('asks at once and every minute while the page is seen', async () => {
    const t = setup([() => Promise.resolve(1), () => Promise.resolve(2)]);
    watchRevision(t.deps);
    await flush();
    expect(t.seen).toEqual([1]);
    expect(t.live()).toHaveLength(1);
    expect(t.live()[0]!.ms).toBe(60_000);
    t.live()[0]!.fn();
    await flush();
    expect(t.seen).toEqual([1, 2]);
  });

  it('stops asking while hidden and asks again when shown', async () => {
    const t = setup([() => Promise.resolve(1), () => Promise.resolve(3)]);
    watchRevision(t.deps);
    await flush();
    t.show(false);
    expect(t.live()).toHaveLength(0);
    expect(t.fetchRevision).toHaveBeenCalledTimes(1);
    t.show(true);
    await flush();
    expect(t.seen).toEqual([1, 3]);
    expect(t.live()).toHaveLength(1);
  });

  it('says nothing and goes on when the server cannot answer', async () => {
    const t = setup([() => Promise.reject(new Error('red')), () => Promise.resolve(4)]);
    watchRevision(t.deps);
    await flush();
    expect(t.seen).toEqual([]);
    t.live()[0]!.fn();
    await flush();
    expect(t.seen).toEqual([4]);
  });

  it('asks one at a time, and nothing once stopped', async () => {
    let resolve: (n: number) => void = () => undefined;
    const t = setup([() => new Promise<number>((r) => { resolve = r; })]);
    const stop = watchRevision(t.deps);
    t.live()[0]!.fn();
    expect(t.fetchRevision).toHaveBeenCalledTimes(1);
    stop();
    resolve(5);
    await flush();
    expect(t.seen).toEqual([]);
    expect(t.live()).toHaveLength(0);
    expect(t.hasListener()).toBe(false);
  });
});
