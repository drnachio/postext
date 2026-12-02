import { describe, it, expect, beforeAll } from 'vitest';
import { initMusicEngine, renderScore, type ScoreRenderOptions } from '../../music/index.js';
import { flattenVerovioSvg } from '../../music/flatten.js';

const ODE = `X:1
T:Ode to Joy
C:L. van Beethoven
M:4/4
L:1/4
K:D
FFGA|AGFE|DDEF|F3/2E/2E2|FFGA|AGFE|DDEF|E3/2D/2D2|
EEFD|EF/2G/2FD|EF/2G/2FE|DEA,2|FFGA|AGFE|DDEF|E3/2D/2D2|]
`;

const OPTS: ScoreRenderOptions = {
  staffSizePx: 24, font: 'Bravura', spacing: 1, barNumbers: 'system', systemSpacing: 4,
};

describe('music engine', () => {
  beforeAll(async () => { await initMusicEngine(); }, 60_000);

  it('engraves ABC into one slice per system, narrower measures giving more systems', () => {
    const wide = renderScore(ODE, 'abc', 700, OPTS);
    const narrow = renderScore(ODE, 'abc', 300, OPTS);
    expect(wide.error).toBeUndefined();
    expect(wide.systems.length).toBeGreaterThan(0);
    expect(narrow.systems.length).toBeGreaterThan(wide.systems.length);
    for (const s of narrow.systems) {
      expect(s.widthPx).toBe(300);
      expect(s.heightPx).toBeGreaterThan(24);
      expect(s.items.some((i) => i.type === 'path' && i.fill)).toBe(true);
      expect(s.items.some((i) => i.type === 'path' && !i.fill)).toBe(true);
      expect(s.svg).not.toMatch(/<use|<style|<svg[^>]*><svg/);
    }
    expect(wide.title).toBe('Ode to Joy');
    expect(wide.composer).toBe('L. van Beethoven');
  });

  it('keeps every painted item inside the slice', () => {
    const r = renderScore(ODE, 'abc', 400, OPTS);
    for (const s of r.systems) {
      for (const it of s.items) {
        if (it.type !== 'path') continue;
        const nums = it.d.match(/-?\d*\.?\d+(?:e-?\d+)?/g)!.map(Number);
        const xs = nums.filter((_, k) => k % 2 === 0);
        expect(Math.min(...xs)).toBeGreaterThan(-5);
        expect(Math.max(...xs)).toBeLessThan(405);
      }
    }
  });

  it('engraves a four-part chorale written in Humdrum', () => {
    const kern = [
      '**kern\t**kern\t**kern\t**kern',
      '*clefF4\t*clefGv2\t*clefG2\t*clefG2',
      '*k[f#]\t*k[f#]\t*k[f#]\t*k[f#]',
      '*M4/4\t*M4/4\t*M4/4\t*M4/4',
      '4GG\t4B\t4d\t4b',
      '4D\t4d\t4f#\t4a',
      '4E\t4B\t4e\t4g',
      '4D\t4d\t4f#\t4a',
      '=\t=\t=\t=',
      '1GG\t1B\t1d\t1g',
      '==\t==\t==\t==',
      '*-\t*-\t*-\t*-',
    ].join('\n');
    const r = renderScore(kern, 'humdrum', 500, OPTS);
    expect(r.error).toBeUndefined();
    expect(r.systems.length).toBeGreaterThan(0);
    // Four staves: a system much taller than one staff.
    expect(r.systems[0]!.heightPx).toBeGreaterThan(OPTS.staffSizePx * 4);
    // The bracket joining the staves stays inside the slice.
    for (const it of r.systems[0]!.items) {
      if (it.type !== 'path') continue;
      for (const m of it.d.matchAll(/[MLC]([^A-Za-z]*)/g)) {
        const xs = m[1]!.trim().split(/[\s,]+/).map(Number).filter((_, k) => k % 2 === 0);
        expect(Math.min(...xs)).toBeGreaterThanOrEqual(-0.01);
      }
    }
  });

  it('prints bar numbers at each system, on every bar, or not at all', () => {
    const bars = `X:1\nM:4/4\nL:1/4\nK:C\n${'CDEF|GABc|cBAG|FEDC|'.repeat(3)}]\n`;
    const words = (barNumbers: ScoreRenderOptions['barNumbers']) =>
      renderScore(bars, 'abc', 330, { ...OPTS, barNumbers }).systems.map((s) => s.items.filter((i) => i.type === 'text').map((i) => (i as { text: string }).text));
    const system = words('system');
    expect(system[0]).toEqual([]);
    expect(system.slice(1).every((w) => w.length === 1 && /^\d+$/.test(w[0]!))).toBe(true);
    expect(words('every').flat().length).toBeGreaterThan(system.flat().length);
    expect(words('none').flat()).toEqual([]);
  });

  it('keeps a two-digit bar number at a system start inside the slice (#1310)', () => {
    const tune = `X:1\nM:6/8\nL:1/8\nK:Am\n${'A | c2 d e>fe | d2 B G>AB | c2 A A>^GA | B2 ^G E2 A |\n'.repeat(4)}]\n`;
    const r = renderScore(tune, 'abc', 472, { ...OPTS, staffSizePx: 20.8, spacing: 1.6 });
    const numbers = r.systems.flatMap((s) => s.items.filter((i) => i.type === 'text')) as Array<{ text: string; x: number; sizePx: number; anchor?: string }>;
    expect(numbers.some((n) => n.text.length >= 2)).toBe(true);
    for (const n of numbers) {
      // Centred on x: half its width (about half an em a digit) left of it.
      const half = n.anchor === 'middle' ? (n.text.length * n.sizePx * 0.5) / 2 : 0;
      expect(n.x - half).toBeGreaterThanOrEqual(0);
    }
  });

  it('keeps a chord symbol\'s raised figure smaller and on its own baseline (**harm)', () => {
    const kern = ['**kern\t**harm', '*clefF4\t*', '*M4/4\t*', '4G\tI', '4D\tV7', '4C\tIV', '4G\tI', '==\t==', '*-\t*-'].join('\n');
    const words = renderScore(kern, 'humdrum', 600, OPTS).systems.flatMap((s) => s.items.filter((i) => i.type === 'text')) as Array<{ text: string; x: number; y: number; sizePx: number }>;
    const v = words.find((w) => w.text === 'V');
    const seven = words.find((w) => w.text === '7');
    expect(v).toBeDefined();
    expect(seven).toBeDefined();
    expect(seven!.sizePx).toBeLessThan(v!.sizePx);
    expect(seven!.y).not.toBeCloseTo(v!.y, 1);
    expect(seven!.x).toBeGreaterThan(v!.x);
    expect(words.some((w) => w.text === 'V7')).toBe(false);
  });

  it('paints no dots but the augmentation dots of the notes (#1743)', () => {
    const tune = 'X:1\nM:3/4\nL:1/8\nK:G\nD2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]';
    const r = renderScore(tune, 'abc', 300, { ...OPTS, font: 'Leland' });
    // A dot is four curves round a circle: a quarter turn on from its left
    // point, it is as far up as it is across. A notehead is slanted.
    const isDot = (d: string) => {
      const n = d.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
      return n.length === 26 && Math.abs(n[0]! - n[24]!) < 0.01
        && Math.abs((n[6]! - n[0]!) - (n[1]! - n[7]!)) < 0.01
        && Math.abs(n[13]! - n[1]!) < 0.01;
    };
    const dots = r.systems.map((s) => s.items.filter((i) => i.type === 'path' && i.fill && isDot(i.d)));
    expect(dots.slice(0, -1).flat()).toEqual([]);
    // The last bar's dotted half note, the only one.
    expect(dots.at(-1)).toHaveLength(1);
  });

  it('reports a source that does not load', () => {
    const r = renderScore('<not-music/>', 'mei', 400, OPTS);
    expect(r.systems).toHaveLength(0);
  });
});

describe('flattenVerovioSvg', () => {
  // Verovio 6.4's markup: its stylesheet hides `g.placeholder`.
  it('leaves out the placeholders of the milestones (#1743)', () => {
    const svg = `<svg><style type="text/css">g.placeholder {visibility:hidden}</style>
      <svg class="definition-scale" viewBox="0 0 9000 1800"><g class="page-margin" transform="translate(0, 0)"><g class="system">
        <g class="section placeholder systemMilestone"><ellipse cx="0" cy="-270" rx="90" ry="90" /></g>
        <g class="pb placeholder"><ellipse cx="0" cy="0" rx="90" ry="90" /></g>
        <g class="dots"><ellipse cx="7835" cy="990" rx="36" ry="36" /></g>
        <g class="sb placeholder"><ellipse cx="9001" cy="0" rx="90" ry="90" /></g>
      </g></g></svg></svg>`;
    for (const options of [undefined, { skipClasses: ['mNum'] }]) {
      const { items } = flattenVerovioSvg(svg, 300, options)!;
      expect(items).toHaveLength(1);
      expect(items[0]).toMatchObject({ type: 'path', fill: true });
      expect((items[0] as { d: string }).d).toMatch(/^M259\.967 33C/);
    }
  });
});
