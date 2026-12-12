// A text rewritten piece by piece, with the map of its offsets back to the
// text it was made from (#1960 conditions, #1961 glossary uses).

/** Builds the read text and the offset map back to the Markdown. */
export class Emitter {
  text = '';
  /** Where each piece begins: in the text, in the Markdown, and whether it
   *  is copied (offsets advance together) or put in (all at `o`). */
  private pieces: Array<{ t: number; o: number; copy: boolean }> = [];
  constructor(private readonly sourceLength: number) {}
  copyText(source: string, start: number, end: number): void {
    if (end <= start) return;
    this.pieces.push({ t: this.text.length, o: start, copy: true });
    this.text += source.slice(start, end);
  }
  private source = '';
  bind(source: string): this {
    this.source = source;
    return this;
  }
  copy(start: number, end: number): void {
    this.copyText(this.source, start, end);
  }
  insert(value: string, at: number): void {
    if (value === '') return;
    this.pieces.push({ t: this.text.length, o: at, copy: false });
    this.text += value;
  }
  skip(_start: number, _end: number): void {
    // Nothing is written: the next piece carries its own offset.
  }
  toOriginal(): (offset: number) => number {
    const pieces = this.pieces;
    const total = this.text.length;
    const sourceLength = this.sourceLength;
    return (offset: number): number => {
      if (offset >= total) {
        const last = pieces[pieces.length - 1];
        if (!last) return sourceLength;
        return last.copy ? last.o + (total - last.t) : last.o;
      }
      let lo = 0, hi = pieces.length - 1;
      while (lo < hi) {
        const mid = (lo + hi + 1) >> 1;
        if (pieces[mid]!.t <= offset) lo = mid;
        else hi = mid - 1;
      }
      const p = pieces[lo];
      if (!p) return offset;
      return p.copy ? p.o + (offset - p.t) : p.o;
    };
  }
}
