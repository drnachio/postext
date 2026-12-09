import { describe, expect, it, vi } from 'vitest';
import { BUDGET, WholeBuild } from '../../ahead/whole.js';
import { createMeasurementCache } from '../../measure/index.js';
import { initMathEngine, isMathReady } from '../../math/index.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, build } from '../editing/kit.js';

// #1880: what a whole build on the page's thread takes is not judged on the
// page's first, cold builds. A build made before the maths engine ran here,
// or the one that started it, is not timed, and a chapter that overran the
// budget is timed again from time to time while the host is idle.

// Each whole build takes `cost` milliseconds on the clock the builds are
// timed by.
const clock = vi.hoisted(() => ({ t: 0, cost: 0, builds: 0 }));
vi.mock('../../pipeline/index.js', async (importOriginal) => {
  const real = await importOriginal<typeof import('../../pipeline/index.js')>();
  return {
    ...real,
    buildDocument: (...args: Parameters<typeof real.buildDocument>) => {
      clock.builds++;
      clock.t += clock.cost;
      return real.buildDocument(...args);
    },
  };
});

installSizedStub();

const { long, config } = JUSTIFIED;
const MARKDOWN = Array.from({ length: 30 }, () => long).join('\n\n');
const ENTER = { start: long.length, end: long.length, text: '\n\n' };

const setUp = (markdown: string) => {
  let shown = build(markdown, config, true);
  clock.t = 0;
  clock.builds = 0;
  const whole = new WholeBuild({ editing: true }, config, createMeasurementCache(), BUDGET, () => clock.t);
  // The host readies the caret at each idle moment, `every` ms apart.
  const idle = (ms: number, every = 50): void => {
    for (const end = clock.t + ms; clock.t < end; clock.t += every) whole.ready(shown, markdown);
  };
  // The worker's next layout, shown.
  const show = (): void => {
    const builds = clock.builds;
    shown = build(markdown, config, true);
    clock.builds = builds;
  };
  return { shown, whole, idle, show, pages: shown.pages.length };
};

describe('a chapter whose first whole builds overran the budget', () => {
  it('is laid out ahead once its later builds come in under the budget', () => {
    const { shown, whole, idle, pages } = setUp(MARKDOWN);
    expect(pages).toBeGreaterThan(1);
    // A cold page: three budgets a build.
    clock.cost = 3 * BUDGET;
    idle(1000);
    // A build that fills the measurements, then three timed.
    expect(clock.builds).toBe(4);
    expect(whole.fits(pages, MARKDOWN)).toBe(false);
    expect(whole.layOut(shown, MARKDOWN, ENTER)).toBe('budget');
    expect(clock.builds).toBe(4);
    // Warm: half a budget a build. The chapter is timed again, and at each
    // idle moment while the builds fit, until the estimate follows them.
    clock.cost = BUDGET / 2;
    idle(2000);
    expect(whole.fits(pages, MARKDOWN)).toBe(true);
    expect(clock.builds).toBe(7);
    const laid = whole.layOut(shown, MARKDOWN, ENTER);
    expect(typeof laid).toBe('object');
    // Once it fits, the idle moments build nothing more.
    const builds = clock.builds;
    idle(10_000);
    expect(clock.builds).toBe(builds);
  });

  it('is not built on every key while it stays over, and is timed again the more rarely the more it overruns', () => {
    const rechecks = (cost: number): number => {
      const { shown, whole, idle, pages } = setUp(MARKDOWN);
      clock.cost = cost;
      idle(1000);
      const first = clock.builds;
      for (let i = 0; i < 50; i++) expect(whole.layOut(shown, MARKDOWN, ENTER)).toBe('budget');
      expect(clock.builds).toBe(first);
      idle(60_000);
      expect(whole.fits(pages, MARKDOWN)).toBe(false);
      return clock.builds - first;
    };
    const near = rechecks(3 * BUDGET);
    const far = rechecks(10 * BUDGET);
    // One every half a second for each budget a build takes: they take
    // one part in 500 / BUDGET of the idle time.
    expect(near).toBeGreaterThan(0);
    expect(near).toBeLessThanOrEqual(60_000 / (500 * 3));
    expect(far).toBeGreaterThan(0);
    expect(far).toBeLessThanOrEqual(60_000 / (500 * 10));
    expect(far).toBeLessThan(near);
  });
});

describe('the whole builds of a chapter with formulas', () => {
  it('are timed only once the maths engine runs here, not while it starts', async () => {
    const formula = 'The keeper wrote $\\sum_{i=1}^{n} h_i^2 + \\frac{a}{b}$ on the lid of each hive at dawn, then walked on.';
    const markdown = [formula, ...Array.from({ length: 30 }, () => long)].join('\n\n');
    expect(isMathReady()).toBe(false);
    const { whole, idle, show, pages } = setUp(markdown);
    // The page is cold while the engine loads.
    clock.cost = 6 * BUDGET;
    // The first build sets the formula as a placeholder box and starts the
    // engine; nothing is built while it starts.
    idle(1000);
    expect(clock.builds).toBe(1);
    expect(whole.fits(pages, markdown)).toBe(false);
    await initMathEngine();
    // The worker's layout, its formulas set.
    show();
    clock.cost = BUDGET / 2;
    // The timings start over: a build that sets the formulas, then three
    // timed.
    idle(1000);
    expect(clock.builds).toBe(5);
    expect(whole.fits(pages, markdown)).toBe(true);
  });
});
