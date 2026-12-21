import { describe, it, expect } from 'vitest';
import {
  computeBreakpoints,
  computeBreakpointsTs,
  richTokensToItems,
  type KPItem,
  type KPBox,
  type KPGlue,
  type KPPenalty,
  type KPOptions,
} from '../../knuthPlass/index.js';

// ---------------------------------------------------------------------------
// Helpers to build items manually
// ---------------------------------------------------------------------------

function box(width: number, sourceIndex = 0): KPBox {
  return { type: 'box', width, sourceIndex };
}

function glue(width: number, stretch: number, shrink: number, sourceIndex = 0): KPGlue {
  return { type: 'glue', width, stretch, shrink, sourceIndex };
}

function penalty(width: number, pen: number, flagged = false, sourceIndex = 0): KPPenalty {
  return { type: 'penalty', width, penalty: pen, flagged, sourceIndex };
}

function finalItems(): KPItem[] {
  return [
    glue(0, Number.MAX_SAFE_INTEGER, 0, -1),
    penalty(0, -10000, false, -1),
  ];
}

const defaultOptions: KPOptions = {
  lineWidth: () => 100,
  normalSpaceWidth: 10,
  maxStretchRatio: 1.5,
  minShrinkRatio: 0.8,
};

describe('runt penalty option', () => {
  it('accepts runtPenalty + runtMinWidth without crashing and returns valid breaks', () => {
    const items: KPItem[] = [
      box(30, 0),
      glue(10, 5, 2, 1),
      box(30, 2),
      ...finalItems(),
    ];
    const withRunt = computeBreakpoints(items, {
      ...defaultOptions,
      runtPenalty: 1500,
      runtMinWidth: 50,
    });
    const without = computeBreakpoints(items, defaultOptions);
    expect(withRunt.length).toBeGreaterThan(0);
    expect(without.length).toBeGreaterThan(0);
  });

  it('runtPenalty=0 produces identical breaks to omitting the option', () => {
    const items: KPItem[] = [
      box(30, 0),
      glue(10, 5, 2, 1),
      box(30, 2),
      glue(10, 5, 2, 3),
      box(30, 4),
      ...finalItems(),
    ];
    const withZero = computeBreakpoints(items, {
      ...defaultOptions,
      runtPenalty: 0,
      runtMinWidth: 50,
    });
    const without = computeBreakpoints(items, defaultOptions);
    expect(withZero).toEqual(without);
  });
});

// ---------------------------------------------------------------------------
// Looseness (TeX \looseness=+1) — column balancing's "run a paragraph long"
// ---------------------------------------------------------------------------

describe('looseness option', () => {
  /** Six 25px words. Natural fit at lineWidth 100 is 3+3 words (two lines,
   *  r ≈ 0.1). With generous glue stretch a 2+2+2 split (three lines,
   *  r ≈ 0.89 < 1) is feasible — the looseness target. */
  const sixWords = (stretch: number): KPItem[] => [
    box(25, 0), glue(10, stretch, 3, 1),
    box(25, 2), glue(10, stretch, 3, 3),
    box(25, 4), glue(10, stretch, 3, 5),
    box(25, 6), glue(10, stretch, 3, 7),
    box(25, 8), glue(10, stretch, 3, 9),
    box(25, 10),
    ...finalItems(),
  ];

  it('produces exactly one more line when feasible within the stretch limit', () => {
    const natural = computeBreakpoints(sixWords(45), defaultOptions);
    const loose = computeBreakpoints(sixWords(45), { ...defaultOptions, looseness: 1 });
    expect(natural.length).toBe(2);
    expect(loose.length).toBe(3);
  });

  it('keeps every loose line within the available glue stretch', () => {
    const items = sixWords(45);
    const breaks = computeBreakpoints(items, { ...defaultOptions, looseness: 1 });
    expect(breaks.length).toBe(3);
    // Reconstruct line content widths and assert slack ≤ stretch for every
    // line except the ragged last one.
    let start = 0;
    for (let li = 0; li < breaks.length - 1; li++) {
      const end = breaks[li]!;
      let content = 0;
      let stretch = 0;
      for (let i = start; i < end; i++) {
        const it = items[i]!;
        if (it.type === 'box') content += it.width;
        else if (it.type === 'glue') { content += it.width; stretch += it.stretch; }
      }
      const slack = 100 - content;
      expect(slack).toBeGreaterThanOrEqual(0);
      expect(slack).toBeLessThan(stretch); // r < 1 — below the user's limit
      start = end + 1;
    }
  });

  it('falls back to the natural break count when the extra line would over-stretch', () => {
    // Tight glue: any 3-line chain needs a line with r ≥ 1 (class 3) — vetoed.
    const natural = computeBreakpoints(sixWords(12), defaultOptions);
    const loose = computeBreakpoints(sixWords(12), { ...defaultOptions, looseness: 1 });
    expect(loose).toEqual(natural);
  });

  it('looseness 0 / omitted produces identical breaks (regression guard)', () => {
    const withZero = computeBreakpoints(sixWords(45), { ...defaultOptions, looseness: 0 });
    const without = computeBreakpoints(sixWords(45), defaultOptions);
    expect(withZero).toEqual(without);
  });

  /** Six 30px words. At lineWidth 100 two words fit comfortably (70 + 30 of
   *  slack), three only by shrinking the two spaces to the limit — so the
   *  natural setting is three lines and a two-line chain, feasible but
   *  costly, is the tight target. */
  const sixWide = (shrink: number): KPItem[] => [
    box(30, 0), glue(10, 40, shrink, 1),
    box(30, 2), glue(10, 40, shrink, 3),
    box(30, 4), glue(10, 40, shrink, 5),
    box(30, 6), glue(10, 40, shrink, 7),
    box(30, 8), glue(10, 40, shrink, 9),
    box(30, 10),
    ...finalItems(),
  ];

  it('produces exactly one line fewer when the spaces can carry it', () => {
    const natural = computeBreakpoints(sixWide(5), defaultOptions);
    const tight = computeBreakpoints(sixWide(5), { ...defaultOptions, looseness: -1 });
    expect(natural.length).toBe(3);
    expect(tight.length).toBe(2);
  });

  it('falls back to the natural break count when no shorter chain is feasible', () => {
    // Rigid glue: the shorter line would shrink its spaces past the limit,
    // so no node of that length ever enters the set.
    const natural = computeBreakpoints(sixWide(1), defaultOptions);
    const tight = computeBreakpoints(sixWide(1), { ...defaultOptions, looseness: -1 });
    expect(tight).toEqual(natural);
  });
});

// ---------------------------------------------------------------------------
// Core algorithm tests
// ---------------------------------------------------------------------------

describe('computeBreakpoints', () => {
  it('produces a single break for text that fits one line', () => {
    const items: KPItem[] = [
      box(30, 0),
      glue(10, 5, 2, 1),
      box(30, 2),
      ...finalItems(),
    ];
    const breaks = computeBreakpoints(items, defaultOptions);
    // Should break at the forced penalty (last item)
    expect(breaks.length).toBe(1);
  });

  it('produces two breaks when content exceeds one line', () => {
    const items: KPItem[] = [
      box(40, 0),
      glue(10, 5, 2, 1),
      box(40, 2),
      glue(10, 5, 2, 3),
      box(40, 4),
      ...finalItems(),
    ];
    // Total natural width: 40+10+40+10+40 = 140 > 100
    const breaks = computeBreakpoints(items, defaultOptions);
    expect(breaks.length).toBe(2);
  });

  it('handles forced breaks (hard line breaks)', () => {
    const items: KPItem[] = [
      box(20, 0),
      penalty(0, -10000, false, 1), // forced break
      box(20, 2),
      ...finalItems(),
    ];
    const breaks = computeBreakpoints(items, defaultOptions);
    expect(breaks.length).toBe(2);
    // First break at the forced penalty
    expect(breaks[0]).toBe(1);
  });

  it('handles empty item list gracefully', () => {
    const items = finalItems();
    const breaks = computeBreakpoints(items, defaultOptions);
    expect(breaks.length).toBe(1); // Just the forced final break
  });

  it('handles a single oversized box via emergency fallback', () => {
    const items: KPItem[] = [
      box(200, 0), // way wider than 100
      ...finalItems(),
    ];
    const breaks = computeBreakpoints(items, defaultOptions);
    expect(breaks.length).toBeGreaterThanOrEqual(1);
  });

  it('respects variable line widths', () => {
    const items: KPItem[] = [
      box(30, 0),
      glue(10, 5, 2, 1),
      box(30, 2),
      glue(10, 5, 2, 3),
      box(30, 4),
      ...finalItems(),
    ];
    // First line narrow, subsequent lines wide
    const breaks = computeBreakpoints(items, {
      ...defaultOptions,
      lineWidth: (li) => li === 0 ? 50 : 200,
    });
    // Line 0 can only fit ~50px, so first word breaks early
    expect(breaks.length).toBe(2);
  });

  it('penalizes consecutive hyphens', () => {
    // Two words with soft-hyphen breaks
    const items: KPItem[] = [
      box(35, 0), // "exam"
      penalty(5, 50, true, 1), // soft hyphen
      box(20, 2), // "ple"
      glue(10, 5, 2, 3),
      box(35, 4), // "docu"
      penalty(5, 50, true, 5), // soft hyphen
      box(20, 6), // "ment"
      ...finalItems(),
    ];
    const breaks = computeBreakpoints(items, {
      ...defaultOptions,
      lineWidth: () => 60,
    });
    expect(breaks.length).toBeGreaterThanOrEqual(1);
  });

  it('produces ragged last line (no demerits for short final line)', () => {
    const items: KPItem[] = [
      box(40, 0),
      glue(10, 5, 2, 1),
      box(40, 2),
      glue(10, 5, 2, 3),
      box(10, 4), // short last word
      ...finalItems(),
    ];
    const breaks = computeBreakpoints(items, defaultOptions);
    // The algorithm should produce breaks without penalizing the short last line
    expect(breaks.length).toBeGreaterThanOrEqual(1);
  });
});

// ---------------------------------------------------------------------------
// Adapter: richTokensToItems
// ---------------------------------------------------------------------------

describe('richTokensToItems', () => {
  it('converts space tokens to glue items', () => {
    const tokens = [
      { text: 'hello', bold: false, italic: false, kind: 'text' as const, width: 50 },
      { text: ' ', bold: false, italic: false, kind: 'space' as const, width: 10 },
      { text: 'world', bold: false, italic: false, kind: 'text' as const, width: 50 },
    ];
    const items = richTokensToItems(tokens, 10, 1.5, 0.8);
    // box, glue, box, final-glue, final-penalty
    expect(items.length).toBe(5);
    expect(items[0]!.type).toBe('box');
    expect(items[1]!.type).toBe('glue');
    expect(items[2]!.type).toBe('box');
  });

  it('decomposes hyphenatable words into sub-boxes with penalties', () => {
    const tokens = [
      {
        text: 'example',
        bold: false,
        italic: false,
        kind: 'text' as const,
        width: 70,
        breakPoints: [{ charIndex: 4, widthBefore: 40 }],
        hyphenWidth: 5,
      },
    ];
    const items = richTokensToItems(tokens, 10, 1.5, 0.8);
    // box("exam"), penalty, box("ple"), final-glue, final-penalty
    expect(items.length).toBe(5);
    expect(items[0]!.type).toBe('box');
    expect((items[0] as KPBox).width).toBe(40);
    expect(items[1]!.type).toBe('penalty');
    expect((items[1] as KPPenalty).flagged).toBe(true);
    expect((items[1] as KPPenalty).width).toBe(5);
    expect(items[2]!.type).toBe('box');
    expect((items[2] as KPBox).width).toBe(30); // 70 - 40
  });

  it('preserves bold/italic metadata', () => {
    const tokens = [
      { text: 'bold', bold: true, italic: false, kind: 'text' as const, width: 40 },
    ];
    const items = richTokensToItems(tokens, 10, 1.5, 0.8);
    const meta = items[0]!.meta as { bold: boolean; italic: boolean };
    expect(meta.bold).toBe(true);
    expect(meta.italic).toBe(false);
  });
});

// ---------------------------------------------------------------------------
// Integration: K-P produces fewer loose lines than greedy
// ---------------------------------------------------------------------------

describe('K-P vs greedy quality', () => {
  it('K-P can redistribute words for more even spacing', () => {
    // Simulate: 5 words of varying width, line width = 100
    // Greedy would stuff first line, leaving second line loose
    const items: KPItem[] = [
      box(45, 0),          // word1
      glue(10, 5, 2, 1),   // space
      box(45, 2),          // word2 (greedy: line 1 = 45+10+45 = 100, perfect)
      glue(10, 5, 2, 3),   // space
      box(20, 4),          // word3
      glue(10, 5, 2, 5),   // space
      box(15, 6),          // word4 (greedy: line 2 = 20+10+15 = 45, very loose)
      ...finalItems(),
    ];

    const breaks = computeBreakpoints(items, defaultOptions);
    expect(breaks.length).toBe(2);

    // K-P might choose to break after word1 instead, making:
    // Line 1: word1 (45) - stretched but not terrible
    // Line 2: word2 + word3 + word4 (45+10+20+10+15 = 100) - perfect
    // Or keep the greedy solution if it's actually optimal.
    // Either way, the algorithm should produce valid breaks.
    for (const b of breaks) {
      expect(b).toBeGreaterThanOrEqual(0);
      expect(b).toBeLessThan(items.length);
    }
  });
});

describe('the final stretch belongs to the last printed line (#2546)', () => {
  const items = [box(21.564), glue(2.4, 0, 0, 1), box(14.64, 2), ...finalItems()];
  const options: KPOptions = {
    ...defaultOptions, lineWidth: () => 23, lineWidthUniformFrom: 0, normalSpaceWidth: 2.4,
    maxStretchRatio: 1, minShrinkRatio: 1, raggedStretch: 36, runtPenalty: 1000, runtMinWidth: 48,
  };

  for (const solve of [computeBreakpointsTs, computeBreakpoints]) {
    it('never inserts a phantom line to avoid a short final line in ' + solve.name, () => {
      for (const fixedBreaks of [[], [1], [1, 4], [1, 3], [1, 3, 4]]) {
        for (const looseness of [0, -1, 1]) {
          for (const runtGraded of [false, true]) {
            expect(solve(items, { ...options, fixedBreaks, looseness, runtGraded })).toEqual([1, 4]);
          }
        }
      }
    });
    it('keeps explicit blank lines in ' + solve.name, () => {
      const hard = penalty(0, -10000);
      expect(solve([box(10), hard, hard, box(12), ...finalItems()], { ...options, runtPenalty: 0 }))
        .toEqual([1, 2, 5]);
    });
  }
});
