// Finding where a cut fragment goes on by its text (#2275).
import { describe, it, expect } from 'vitest';
import { lineBefore, lineStartingAt, resumeAt } from '../../../pipeline/callouts/calloutLayout/resume.js';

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
  it('falls back to the line before the offset, which leaves no text out', () => {
    expect(lineBefore(lines, 0, 30)).toBe(2);
    expect(lineBefore(lines, 0, 5)).toBe(-1);
  });
});
