// Digests of a layout for `postext check --json` (#1941): two builds of a
// book, on two machines or with two versions, set the same pages when
// their digests agree.
//
//   lines   every line's text, page and hyphen: what a reader reads where
//   places  `lines` and where each block and line stands, to 0.01 px
//
// POSTEXT_LAYOUT_DUMP=<file> also writes the entries `places` digests, one
// a line, so two builds whose digests differ show where (the Measure
// parity workflow prints the first differences).
//
// `places` is the benchmarks' parity hash (scripts/vdtHash.ts, which the
// layout timing workflow copies into older checkouts and so imports nothing
// of its own from here).

import { createHash } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import type { VDTDocument } from 'postext';
import { vdtHash, vdtLines } from '../scripts/vdtHash';

export function lineDigest(docs: readonly VDTDocument[]): string {
  const h = createHash('sha256');
  docs.forEach((doc, d) => {
    h.update(`doc ${d} ${doc.pages.length}\n`);
    for (const b of doc.blocks) for (const l of b.lines) h.update(`${b.pageIndex} ${l.hyphenated ? 1 : 0} ${l.text}\n`);
  });
  return h.digest('hex').slice(0, 16);
}

export function layoutDigests(docs: readonly VDTDocument[]): { pages: number; lines: string; places: string } {
  return { pages: docs.reduce((n, d) => n + d.pages.length, 0), lines: lineDigest(docs), places: vdtHash(docs) };
}

/** Write what `places` digests to the file POSTEXT_LAYOUT_DUMP names, if
 *  it names one. */
export function dumpLayoutPlaces(docs: readonly VDTDocument[]): void {
  const file = process.env.POSTEXT_LAYOUT_DUMP;
  if (file) writeFileSync(file, `${vdtLines(docs).join('\n')}\n`);
}
