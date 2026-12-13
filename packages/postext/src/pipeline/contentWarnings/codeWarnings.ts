// The messages of the code listings' warnings: a line wider than its box
// (`codeOverflow`, #624) and a listing's callout markers that do not match
// the ordered list after it (`codeCallout`, #2010).
import type { ContentWarning } from '../../vdt.js';

export function codeOverflowWarningText(w: Extract<ContentWarning, { kind: 'codeOverflow' }>): string {
  const what = `${w.lines === 1 ? 'A line' : `${w.lines} lines`} of a${w.lang ? ` ${w.lang}` : ''} code listing ${w.lines === 1 ? 'is' : 'are'} wider than its box`;
  return w.mode === 'wrap'
    ? `${what} — turned over`
    : w.mode === 'clip'
      ? `${what} — cut at the box's edge`
      : `${what} — the listing is set at ${Math.round((w.scale ?? 1) * 100)} % of its size, and what still does not fit is turned over`;
}

export function codeCalloutWarningText(w: Extract<ContentWarning, { kind: 'codeCallout' }>): string {
  const n = 'number' in w ? w.number : 'line' in w ? w.line : undefined;
  const what = {
    missingItem: `marker ${n} has no item in the ordered list after the listing`,
    orphanItem: `item ${n} of the list after the listing explains no marker`,
    noList: 'the listing has callout markers but no ordered list right after it',
    outOfOrder: `marker ${n} comes after a higher number`,
    mixedNumbering: 'the listing mixes <.> with numbered markers — they are numbered in order',
    lineOutOfRange: `callouts="…" names line ${n}, past the listing's end — that marker is skipped`,
  }[w.problem];
  return `${w.lang ? `A ${w.lang} code listing` : 'A code listing'}: ${what}`;
}
