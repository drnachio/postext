// Finding where a cut fragment goes on by its text (#2275).
import { describe, it, expect } from 'vitest';
import { lineAfterForcedCut, lineBefore, lineStartingAt, resumeAt } from '../../../pipeline/callouts/calloutLayout/resume.js';

const lines = [0, 12, 25, 40].map((plainStart) => ({ plainStart }));

describe('resume offsets of a cut paragraph (#2275)', () => {
  it('reads the offset of the line past the cut, the heading number left out', () => {
    expect(resumeAt({ lines, plainPrefixLen: 2 } as never, 2)).toEqual({ resume: 23 });
    expect(resumeAt({ lines } as never, 4)).toEqual({});
  });
  it('finds the line starting there, the carried count first', () => {
    expect(lineStartingAt(lines, 0, 25, 2)).toBe(2);
    expect(lineStartingAt(lines, 0, 25, 1)).toBe(2);
    expect(lineStartingAt(lines, 2, 23)).toBe(2);
    expect(lineStartingAt(lines, 0, 30)).toBe(-1);
  });
  it('starts on ink after a synthetic break with the same offset (#2496)', () => {
    const cut = [
      { plainStart: 120, plainEnd: 130 },
      { plainStart: 131, plainEnd: 131, hardBreak: true as const },
      { plainStart: 131, plainEnd: 148 },
    ];
    expect(lineAfterForcedCut(cut, 2, 129)).toBe(2);
    expect(lineStartingAt(cut, 2, 129, 1)).toBe(1);
    expect(lineAfterForcedCut(cut, 2, 121)).toBe(-1);
    expect(lineAfterForcedCut(cut.slice(0, 2), 2, 129)).toBe(1);
    expect(lineAfterForcedCut([cut[1]!, { plainStart: 132, plainEnd: 148 }], 2, 129)).toBe(0);
    expect(lineAfterForcedCut([{ plainStart: 131, plainEnd: 131 }, cut[2]!], 2, 129)).toBe(0);
    expect(lineAfterForcedCut([cut[1]!, cut[1]!], 2, 129)).toBe(0);
  });
  it('falls back to the line before the offset, which leaves no text out', () => {
    expect(lineBefore(lines, 0, 30)).toBe(2);
    expect(lineBefore(lines, 0, 5)).toBe(-1);
  });
});
