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

/** One page's digests (#1963): `text` its lines as read, `places` the
 *  lines and blocks with where they stand (block ids left out, so a
 *  paragraph added before it does not change a page that did not move). */
export interface PageDigest {
  /** 1-based position in the book. */
  position: number;
  /** Stable page id (`::::page{id="…"}`, #2287), when declared. */
  id?: string;
  /** The number it prints ("12", "iv"), else its position. */
  label: string;
  /** 1-based chapter. */
  chapter: number;
  text: string;
  places: string;
}

const r2 = (n: number) => Math.round(n * 100) / 100;

export function pageDigests(docs: readonly VDTDocument[]): PageDigest[] {
  const out: PageDigest[] = [];
  docs.forEach((doc, ci) => {
    const text = doc.pages.map(() => createHash('sha256'));
    const places = doc.pages.map(() => createHash('sha256'));
    for (const b of doc.blocks) {
      const t = text[b.pageIndex];
      const p = places[b.pageIndex];
      if (!t || !p) continue;
      p.update(`${b.type} ${b.columnIndex} ${r2(b.bbox.x)},${r2(b.bbox.y)},${r2(b.bbox.width)},${r2(b.bbox.height)}\n`);
      for (const l of b.lines) {
        t.update(`${l.text}|${l.hyphenated ? 1 : 0}\n`);
        p.update(` ${l.text}|${r2(l.bbox.x)},${r2(l.bbox.y)},${r2(l.bbox.width)}|${r2(l.baseline)}|${l.hyphenated ? 1 : 0}\n`);
      }
    }
    doc.pages.forEach((page, i) => {
      const position = out.length + 1;
      out.push({
        position,
        ...(page.id ? { id: page.id } : {}),
        label: page.explicitPageLabel ? page.pageLabel : String(page.pageLabel || page.pageNumberValue || position),
        chapter: ci + 1,
        text: text[i]!.digest('hex').slice(0, 16),
        places: places[i]!.digest('hex').slice(0, 16),
      });
    });
  });
  return out;
}
