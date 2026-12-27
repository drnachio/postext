// A Word run can look italic because of its face, or look upright
// despite authored emphasis. Interpret removal only with evidence
// from the actual fixed export. A rebuilt map has its own look check.
import type { RunSlant } from './reading/walk.js';

export class FixedEmphasis {
  private recorded?: Uint8Array;
  private cleared?: Set<number>;
  private links?: Set<number>;
  private face = false;

  constructor(private readonly length: number) {}

  /** The writer recorded the direct property separately from the source. */
  written(start: number, end: number): void {
    (this.recorded ??= new Uint8Array(this.length)).fill(1, start, end);
  }

  returned(at: number, slant: RunSlant): void {
    if (slant === 'face') this.face = true;
    if (slant === 'off') (this.cleared ??= new Set()).add(at);
    if (slant === 'link') (this.links ??= new Set()).add(at);
  }

  preserve(before: number, after: number, italic: boolean, link: boolean): boolean {
    // When the map records a source or inherited slant, only a
    // directly emitted italic is a property the user can take off.
    if (this.recorded?.[before]) return !italic;
    // Old maps called a color, an overline or roman in a slanted
    // paragraph italic too. Absence of w:i is inconclusive.
    if (italic) return !this.cleared?.has(after);
    // Saving a link can flatten the surrounding slanted character
    // style into a direct property on Word's Hyperlink style.
    return link && this.face && !!this.links?.has(after);
  }
}
