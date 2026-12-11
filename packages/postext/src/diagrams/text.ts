// The words of a diagram (#1958): measured with the book's measurer in
// the diagram's face, broken into lines at a node's widest measure (never
// hyphenated), each source line break kept.
import { buildFontString } from '../measure/font.js';
import { measureTextWidth } from '../measure/canvas.js';

export interface TextFace {
  family: string;
  size: number;
  weight: number;
  italic?: boolean;
}

export type Measure = (text: string, face: TextFace) => number;

/** Width of `text` set in `face`, by the book's measurer. */
export const measureWith: Measure = (text, face) =>
  measureTextWidth(text, buildFontString(face.family, face.size, String(face.weight), face.italic ? 'italic' : 'normal'));

export interface SetText {
  lines: string[];
  widths: number[];
  width: number;
  /** Line advance, px. */
  lineHeight: number;
  height: number;
  /** Baseline of the first line below the block's top. */
  ascent: number;
}

/** The line advance of words at `size`. */
export const lineHeightOf = (size: number): number => size * 1.22;

/** Break `text` into lines no wider than `maxWidth` (a word wider than
 *  that stands alone). */
export function setText(text: string, face: TextFace, maxWidth: number, measure: Measure = measureWith): SetText {
  const lines: string[] = [];
  const widths: number[] = [];
  const space = measure(' ', face);
  for (const para of text.split('\n')) {
    const words = para.split(/[ \t]+/).filter((w) => w !== '');
    if (words.length === 0) {
      if (text.includes('\n')) { lines.push(''); widths.push(0); }
      continue;
    }
    let cur = '';
    let curW = 0;
    for (const w of words) {
      const ww = measure(w, face);
      if (cur !== '' && curW + space + ww > maxWidth) {
        lines.push(cur);
        widths.push(curW);
        cur = w;
        curW = ww;
      } else {
        curW = cur === '' ? ww : curW + space + ww;
        cur = cur === '' ? w : `${cur} ${w}`;
      }
    }
    lines.push(cur);
    widths.push(curW);
  }
  const lineHeight = lineHeightOf(face.size);
  return {
    lines,
    widths,
    width: widths.reduce((a, b) => Math.max(a, b), 0),
    lineHeight,
    height: lines.length * lineHeight,
    ascent: face.size * 0.93,
  };
}
