// The parity gate of the layout benchmarks (#779): a hash of what a
// reader sees of a layout. A change that moves it is a change of
// behaviour, not an optimisation.

import { createHash } from 'node:crypto';
import type { VDTDocument } from 'postext';

const r2 = (n: number) => Math.round(n * 100) / 100;

/** What a reader sees of the layout, one entry a block or line: every
 *  block's place, every line's text and place, page by page. */
export function vdtLines(docs: readonly VDTDocument[]): string[] {
  const out: string[] = [];
  for (const doc of docs) {
    out.push(`doc ${doc.pages.length}`);
    for (const b of doc.blocks) {
      out.push(`${b.id} ${b.type} ${b.pageIndex}/${b.columnIndex} ${r2(b.bbox.x)},${r2(b.bbox.y)},${r2(b.bbox.width)},${r2(b.bbox.height)}`);
      for (const l of b.lines) out.push(` ${l.text}|${r2(l.bbox.x)},${r2(l.bbox.y)},${r2(l.bbox.width)}|${r2(l.baseline)}|${l.hyphenated ? 1 : 0}`);
    }
  }
  return out;
}

/** The hash of {@link vdtLines}. */
export function vdtHash(docs: readonly VDTDocument[]): string {
  const h = createHash('sha256');
  for (const line of vdtLines(docs)) h.update(`${line}\n`);
  return h.digest('hex').slice(0, 16);
}
