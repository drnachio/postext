import { describe, expect, it } from 'bun:test';
import { textRuns, visualOrder, type TextRun } from '../fonts/textRuns';

// #1943: a measured string in the runs a canvas shapes apart (words,
// scripts, faces, bidi levels), and the order they are drawn in.

const everyFace = () => 0;

function runs(text: string, rtl = false, faceFor: (cp: number) => number = everyFace): TextRun[] {
  const out = textRuns(text, faceFor, rtl);
  if (typeof out === 'string') throw new Error(out);
  return out.runs;
}

const pieces = (text: string, list: TextRun[]) => list.map((r) => text.slice(r.from, r.to));

describe('text runs (#1943)', () => {
  it('cuts at spaces, at a soft hyphen and where the script changes', () => {
    const text = 'co­op a(συν)b';
    const list = runs(text);
    expect(pieces(text, list)).toEqual(['co', 'op', ' ', 'a(', 'συν)', 'b']);
    expect(list.map((r) => r.script)).toEqual(['Latn', 'Latn', undefined, 'Latn', 'Grek', 'Latn']);
  });

  it('gives a word of no letter no script', () => {
    expect(runs('4.0')[0]!.script).toBeUndefined();
    expect(runs('(«')[0]!.script).toBeUndefined();
  });

  it('sets a neutral as its neighbours, or the context, direct it', () => {
    const text = 'الليلة!';
    const ltr = runs(text);
    expect(pieces(text, ltr)).toEqual(['الليلة', '!']);
    expect(ltr.map((r) => r.level)).toEqual([1, 0]);
    // In a right-to-left context the `!` stays with the word.
    expect(runs(text, true).map((r) => r.level)).toEqual([1]);
    // `؛` is a right-to-left character of no script.
    expect(runs('شعر؛')).toHaveLength(1);
    // `۞` is an Arabic character the bidi algorithm counts as neutral.
    expect(runs('۞')[0]!.level).toBe(0);
  });

  it('sets numbers left to right: Arabic-Indic digits at level 2, European ones after Latin at 0', () => {
    expect(runs('١٤٤٨هـ').map((r) => r.level)).toEqual([2, 1]);
    expect(runs('٤٫٠').map((r) => r.level)).toEqual([2]);
    expect(runs('A1').map((r) => r.level)).toEqual([0]);
  });

  it('draws the runs in bidi order', () => {
    const text = 'Postext ١٤٤٨هـ';
    const list = runs(text);
    expect(pieces(text, visualOrder(list))).toEqual(['Postext', ' ', 'هـ', '١٤٤٨']);
  });

  it('cuts where the face changes and says which character no face has', () => {
    const latinOnly = (cp: number) => (cp < 0x0600 ? 0 : cp < 0x0700 ? 1 : -1);
    const text = 'aكb';
    expect(runs(text, false, latinOnly).map((r) => r.face)).toEqual([0, 1, 0]);
    expect(textRuns('a中', latinOnly, false)).toBe('missing U+4E2D');
  });
});
