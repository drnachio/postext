import { describe, expect, it } from 'vitest';
import { runInNewContext } from 'node:vm';
import { PLAYER_SCRIPT, scormWords } from './player.js';
import type { ScoData } from './types.js';

/* eslint-disable @typescript-eslint/no-explicit-any -- a fake DOM, just enough for the player */

/** An element that keeps what the player sets on it. */
class El {
  className = '';
  textContent = '';
  value = '';
  type = '';
  title = '';
  disabled = false;
  style: Record<string, string> = {};
  children: El[] = [];
  parentNode: El | null = null;
  attrs: Record<string, string> = {};
  listeners: Record<string, ((e?: any) => void)[]> = {};
  classList = { add: (): void => undefined };
  contentWindow = null;
  constructor(readonly tag: string) {}
  setAttribute(k: string, v: string): void { this.attrs[k] = v; }
  getAttribute(k: string): string | null { return this.attrs[k] ?? null; }
  appendChild(c: El): El { c.parentNode = this; this.children.push(c); return c; }
  removeChild(c: El): El { this.children = this.children.filter((x) => x !== c); return c; }
  addEventListener(t: string, f: (e?: any) => void): void { (this.listeners[t] ??= []).push(f); }
  get clientWidth(): number { return 800; }
  get clientHeight(): number { return 600; }
  getBoundingClientRect(): { width: number; height: number } { return { width: 800, height: 600 }; }
}

/** Runs the player on `data` and returns its position readout and its
 *  "next" button. */
type Visit = {
  local?: Map<string, string>;
  lms?: Map<string, string>;
  init?: boolean;
  id?: number;
};

function play(data: ScoData, visit: Visit = {}) {
  const all: El[] = [];
  const body = new El('body');
  const holder = new El('script');
  holder.textContent = JSON.stringify(data);
  const doc: any = {
    documentElement: new El('html'),
    body,
    createElement: (tag: string) => { const e = new El(tag); all.push(e); return e; },
    getElementById: (id: string) => (id === 'pt-scorm' ? holder : null),
    querySelector: () => null,
    addEventListener: () => undefined,
  };
  const store = visit.local ?? new Map<string, string>();
  let leave = () => {};
  const initialize = () => String(visit.init !== false);
  const get = (k: string) => visit.lms?.get(k) ?? '';
  const set = (k: string, value: string) => {
    visit.lms!.set(k, value);
    return 'true';
  };
  const win: any = {
    document: doc,
    addEventListener: (type: string, fn: () => void) => { if (type === 'pagehide') leave = fn; },
    crypto: { getRandomValues: (v: Uint32Array) => v.fill(visit.id ?? 1) },
    API: visit.lms && { LMSInitialize: initialize, LMSGetValue: get, LMSSetValue: set },
    API_1484_11: visit.lms && { Initialize: initialize, GetValue: get, SetValue: set },
    setTimeout: () => 0,
    clearTimeout: () => undefined,
    innerWidth: 800,
    innerHeight: 600,
    localStorage: {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
      removeItem: (k: string) => void store.delete(k),
    },
  };
  win.window = win;
  win.parent = win;
  win.self = win;
  runInNewContext(PLAYER_SCRIPT, { window: win, document: doc, JSON, Math, Date, String, parseInt, isNaN });
  const where = all.find((e) => e.className === 'pt-sco-where')!;
  const turns = all.filter((e) => e.className === 'pt-sco-turn');
  return {
    where: () => where.textContent,
    next: () => turns[1]!.listeners.click![0]!(),
    managed: win.PostextScorm.managed as boolean,
    answers: win.PostextScorm.store as Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>,
    leave,
  };
}

function sco(layout: ScoData['layout'], labels: string[]): ScoData {
  return {
    version: '2004',
    layout,
    title: 'Unit',
    book: 'Book',
    lang: 'en',
    dir: 'ltr',
    docs: labels.map((label, i) => ({ href: `content/text/doc-${i + 1}.xhtml`, label })),
    toc: [],
    page: layout === 'fixed' ? { width: 595, height: 842 } : undefined,
    storageKey: 'test',
    exercises: [],
    words: scormWords('en'),
  } as ScoData;
}

describe('the player position (#1721)', () => {
  it('reads a fixed unit as a printed page over its last page', () => {
    const p = play(sco('fixed', ['4', '5', '6']));
    expect(p.where()).toBe('4 of 6');
    p.next();
    expect(p.where()).toBe('5 of 6');
  });

  it('reads a reflowable unit as a section over its count of sections, not its start page', () => {
    // The labels are the pages each section starts on, as the guide's
    // chapter 1 unit carries them.
    const p = play(sco('reflowable', ['5', '10']));
    expect(p.where()).toBe('1 of 2');
    p.next();
    expect(p.where()).toBe('2 of 2');
  });
});

describe.each(['1.2', '2004'] as const)('the SCORM %s answer store (#2823)', (version) => {
  const data = { ...sco('fixed', ['1']), version };
  const key = 'test:page:quiz';
  const value = JSON.stringify({ v: { q1: [2] }, n: 1, checked: true });

  it('keeps offline answers offline and reads only this attempt when launched by an LMS', () => {
    const local = new Map<string, string>();
    play(data, { local }).answers.setItem(key, 'offline');
    const lms = new Map<string, string>();
    const first = play(data, { local, lms });
    expect(first.answers.getItem(key)).toBeNull();
    first.answers.setItem(key, value);
    first.leave();
    expect(play(data, { local, lms }).answers.getItem(key)).toBe(value);
    expect(play(data, { local, lms: new Map() }).answers.getItem(key)).toBeNull();
    const failed = play(data, { local, lms, init: false });
    expect(failed.managed).toBe(true);
    expect(failed.answers.getItem(key)).toBeNull();
    failed.answers.setItem(key, 'temporary');
    expect(failed.answers.getItem(key)).toBe('temporary');
    const standalone = play(data, { local });
    expect(standalone.managed).toBe(false);
    expect(standalone.answers.getItem(key)).toBe('offline');
    expect(local.size).toBe(1);
  });

  it('keeps long answers for the same attempt, even after a different learner answers', () => {
    const local = new Map<string, string>();
    const limit = version === '1.2' ? 4096 : 64000;
    const saved = [new Map<string, string>(), new Map<string, string>()];
    const long = (i: number) => JSON.stringify({ v: { q1: String(i).repeat(limit) }, n: 2, checked: true });
    for (const [i, lms] of saved.entries()) {
      const current = play(data, { local, lms, id: i + 1 });
      expect(current.answers.getItem(key)).toBeNull();
      current.answers.setItem(key, long(i));
      current.leave();
      expect(lms.get('cmi.suspend_data')!.length).toBeLessThanOrEqual(limit);
    }
    for (const [i, lms] of saved.entries()) {
      const otherBrowser = play(data, { lms: new Map(lms) }).answers.getItem(key);
      expect(JSON.parse(otherBrowser!)).toMatchObject({ n: 2, checked: true });
      expect(JSON.parse(otherBrowser!).v).toEqual({});
      const resumed = play(data, { local, lms });
      expect(resumed.answers.getItem(key)).toBe(long(i));
      resumed.answers.removeItem(key);
      resumed.leave();
      expect(play(data, { local, lms }).answers.getItem(key)).toBeNull();
    }
    expect(local.size).toBe(0);
  });

  it('forgets a stale overflow copy if replacing it exceeds the browser quota', () => {
    const local = new Map<string, string>();
    const lms = new Map<string, string>();
    const long = (n: number) => JSON.stringify({ v: { q1: String(n).repeat(65000) }, n, checked: true });
    const first = play(data, { local, lms });
    first.answers.setItem(key, long(1));
    first.leave();
    expect(local.size).toBe(1);
    const resumed = play(data, { local, lms });
    expect(resumed.answers.getItem(key)).toBe(long(1));
    local.set = () => { throw new Error('QuotaExceededError'); };
    resumed.answers.setItem(key, long(2));
    resumed.leave();
    expect(JSON.parse(lms.get('cmi.suspend_data')!)).not.toHaveProperty('b');
    expect(local.size).toBe(0);
    const answers = play(data, { local, lms }).answers.getItem(key);
    expect(JSON.parse(answers!)).toMatchObject({ v: {}, n: 2, checked: true });
  });

  it('can read the saved counts of a legacy attempt without borrowing an offline answer', () => {
    const counts = JSON.stringify({ n: 3, checked: true, c: 1 });
    const lms = new Map([['cmi.suspend_data', JSON.stringify({ a: { 'page:quiz': counts } })]]);
    const local = new Map([[key, value]]);
    const restored = JSON.parse(play(data, { local, lms }).answers.getItem(key)!);
    expect(restored).toMatchObject({ n: 3, checked: true });
    expect(restored.v).toEqual({});
  });
});
