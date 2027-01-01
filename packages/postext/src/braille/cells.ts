import type { CodeTable } from './codes.js';

// Braille cells (#1977): written as Unicode braille patterns (U+2800 +
// the dots' bits) inside the writer, and as North American Braille ASCII
// in a BRF file.

/** The blank cell. */
export const BLANK = '\u2800';

/** The cell of `dots`, written as their numbers: `cell('2346')` is ⠮. */
export function cell(dots: string): string {
  let bits = 0;
  for (const d of dots) {
    const n = Number(d);
    if (n >= 1 && n <= 8) bits |= 1 << (n - 1);
  }
  return String.fromCharCode(0x2800 + bits);
}

/** Several cells, their dots separated by `-`: `cells('6-1')` is ⠠⠁. */
export const cells = (dots: string): string => dots.split('-').map(cell).join('');

/** Whether `ch` is a braille pattern (the blank cell included). */
export const isCell = (ch: string): boolean => {
  const c = ch.charCodeAt(0);
  return c >= 0x2800 && c <= 0x28ff;
};

/** North American Braille ASCII: the character of each six-dot cell, by
 *  the cell's bits (dot 1 = 1 … dot 6 = 32). */
const ASCII_OF_BITS: string[] = (() => {
  const table: Record<string, string> = {
    ' ': '', '!': '2346', '"': '5', '#': '3456', $: '1246', '%': '146', '&': '12346', "'": '3',
    '(': '12356', ')': '23456', '*': '16', '+': '346', ',': '6', '-': '36', '.': '46', '/': '34',
    '0': '356', '1': '2', '2': '23', '3': '25', '4': '256', '5': '26', '6': '235', '7': '2356', '8': '236', '9': '35',
    ':': '156', ';': '56', '<': '126', '=': '123456', '>': '345', '?': '1456', '@': '4',
    A: '1', B: '12', C: '14', D: '145', E: '15', F: '124', G: '1245', H: '125', I: '24', J: '245',
    K: '13', L: '123', M: '134', N: '1345', O: '135', P: '1234', Q: '12345', R: '1235', S: '234', T: '2345',
    U: '136', V: '1236', W: '2456', X: '1346', Y: '13456', Z: '1356',
    '[': '246', '\\': '1256', ']': '12456', '^': '45', _: '456',
  };
  const out: string[] = new Array<string>(64).fill(' ');
  for (const [ch, dots] of Object.entries(table)) out[cell(dots).charCodeAt(0) - 0x2800] = ch;
  return out;
})();

/** `text`'s cells as Braille ASCII: a blank cell (or a space) is a space;
 *  dots 7 and 8 are dropped, as a six-dot file has no room for them. */
export function brailleAscii(text: string): string {
  let out = '';
  for (const ch of text) {
    if (ch === ' ') out += ' ';
    else if (isCell(ch)) out += ASCII_OF_BITS[(ch.charCodeAt(0) - 0x2800) & 63];
  }
  return out;
}

/** Braille ASCII as cells (lower case read as upper case, as BRF readers do). */
export function asciiBraille(ascii: string): string {
  let out = '';
  for (const ch of ascii.toUpperCase()) {
    const i = ASCII_OF_BITS.indexOf(ch);
    if (i >= 0) out += String.fromCharCode(0x2800 + i);
  }
  return out;
}

/** Whether a cell uses dot 7 or 8 (an eight-dot cell). */
export const isEightDot = (ch: string): boolean => isCell(ch) && (ch.charCodeAt(0) - 0x2800) > 63;

/** A number as the code writes it (a braille page number). */
export function brailleNumber(n: number, table: CodeTable): string {
  return table.numberSign + [...String(n)].map((d) => table.digits[d]!).join('');
}
