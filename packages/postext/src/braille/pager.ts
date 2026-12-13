// Braille pages (#1977): lines of a fixed number of cells, blocks set with
// their first line and runovers at the cells BANA's formats give, and the
// braille page number at the right of each page's last line.

import { BLANK } from './cells.js';
import type { CodeTable } from './codes.js';
import { brailleNumber } from './translate.js';

/** Lines of cells at most `width` long, the first starting at cell
 *  `first`, the rest at `runover` (both counted from 1). A word longer than
 *  a line is divided with a hyphen. */
export function wrapCells(text: string, width: number, first: number, runover: number, hyphen: string): string[] {
  const lines: string[] = [];
  let indent = Math.max(0, first - 1);
  let line = '';
  const room = () => width - indent;
  const flush = () => {
    lines.push(BLANK.repeat(indent) + line);
    line = '';
    indent = Math.max(0, runover - 1);
  };
  for (let word of text.split(BLANK).filter(Boolean)) {
    const need = line ? line.length + 1 + word.length : word.length;
    if (need <= room()) {
      line = line ? line + BLANK + word : word;
      continue;
    }
    if (line) flush();
    while (word.length > room()) {
      const cut = Math.max(1, room() - 1);
      line = word.slice(0, cut) + hyphen;
      word = word.slice(cut);
      flush();
    }
    line = word;
  }
  if (line || lines.length === 0) flush();
  return lines;
}

export class BraillePager {
  readonly pages: string[][] = [];
  private cur: string[] = [];

  constructor(readonly width: number, readonly linesPerPage: number, readonly table: CodeTable) {}

  /** Lines of text a page holds: all but the page number's. */
  get bodyLines(): number {
    return this.linesPerPage - 1;
  }

  /** Lines left on the current page. */
  get left(): number {
    return this.bodyLines - this.cur.length;
  }

  /** Whether nothing is set on the current page yet. */
  get atTop(): boolean {
    return this.cur.length === 0;
  }

  /** Start a new page (nothing when the current one is empty). */
  newPage(): void {
    if (this.cur.length === 0) return;
    this.pages.push(this.cur);
    this.cur = [];
  }

  /** A blank line, unless the page starts here or the line above is blank. */
  blank(): void {
    if (this.cur.length === 0 || this.cur[this.cur.length - 1] === '') return;
    this.push('');
  }

  /** A page break when fewer than `n` lines are left. */
  keep(n: number): void {
    if (this.left < Math.min(n, this.bodyLines)) this.newPage();
  }

  push(line: string): void {
    if (this.cur.length >= this.bodyLines) this.newPage();
    if (line === '' && this.cur.length === 0) return;
    this.cur.push(line.replace(/\u2800+$/u, ''));
  }

  /** Text set from cell `first`, its runovers from `runover`. */
  block(text: string, first: number, runover: number): number {
    const lines = wrapCells(text, this.width, first, runover, this.table.hyphen);
    for (const l of lines) this.push(l);
    return lines.length;
  }

  /** Lines a block of text takes, set as {@link block} sets it. */
  measure(text: string, first: number, runover: number): number {
    return wrapCells(text, this.width, first, runover, this.table.hyphen).length;
  }

  /** Centered lines, three blank cells at least on each side. */
  centeredLines(text: string): string[] {
    const inner = Math.max(4, this.width - 6);
    return wrapCells(text, inner, 1, 1, this.table.hyphen).map((l) => BLANK.repeat(Math.floor((this.width - l.length) / 2)) + l);
  }

  centered(text: string): void {
    for (const l of this.centeredLines(text)) this.push(l);
  }

  /** A line of one cell across the page (a box line). */
  rule(c: string): void {
    this.push(c.repeat(this.width));
  }

  /** Every page, full height, its number at the right of its last line. */
  finish(): string[][] {
    this.newPage();
    return this.pages.map((lines, i) => {
      const page = [...lines];
      while (page.length < this.bodyLines) page.push('');
      const num = brailleNumber(i + 1, this.table);
      page.push(BLANK.repeat(Math.max(0, this.width - num.length)) + num);
      return page;
    });
  }
}
