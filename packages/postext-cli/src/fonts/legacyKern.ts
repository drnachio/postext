// The pair kerning of a face's legacy `kern` table, for the HarfBuzz
// measurer (#1943): the harfbuzzjs build postext-pdf ships leaves that
// table out, while Skia, fontkit (the PDF) and browsers kern with it. IM
// Fell English has no GPOS and kerns `Ve` 104/2048 em closer through it.
//
// Read as HarfBuzz reads it: only when the face's GPOS has no `kern`
// feature; OpenType version 0 subtables of format 0 that are horizontal,
// not minimum values and not cross-stream; values add up, unless a
// subtable says it overrides. The Apple version 1 table is not read.

/** Pair kerning by `left * 65536 + right` glyph ids, font units. */
export type PairKerning = ReadonlyMap<number, number>;

interface Table {
  offset: number;
  length: number;
}

function tables(view: DataView): Map<string, Table> {
  const out = new Map<string, Table>();
  if (view.byteLength < 12) return out;
  const count = view.getUint16(4);
  for (let i = 0; i < count; i++) {
    const at = 12 + i * 16;
    if (at + 16 > view.byteLength) break;
    const tag = String.fromCharCode(view.getUint8(at), view.getUint8(at + 1), view.getUint8(at + 2), view.getUint8(at + 3));
    out.set(tag, { offset: view.getUint32(at + 8), length: view.getUint32(at + 12) });
  }
  return out;
}

function gposKerns(view: DataView, gpos: Table): boolean {
  const list = gpos.offset + view.getUint16(gpos.offset + 6);
  const count = view.getUint16(list);
  for (let i = 0; i < count; i++) {
    const at = list + 2 + i * 6;
    if (view.getUint32(at) === 0x6b65726e) return true; // 'kern'
  }
  return false;
}

/**
 * The pairs a face's legacy `kern` table kerns, or undefined when it has
 * none to apply (no table, an Apple table, or GPOS kerning instead).
 */
export function legacyPairKerning(bytes: Uint8Array): PairKerning | undefined {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  try {
    const all = tables(view);
    const kern = all.get('kern');
    if (!kern) return undefined;
    const gpos = all.get('GPOS');
    if (gpos && gposKerns(view, gpos)) return undefined;
    if (view.getUint16(kern.offset) !== 0) return undefined;
    const end = Math.min(view.byteLength, kern.offset + kern.length);
    const pairs = new Map<number, number>();
    let at = kern.offset + 4;
    const subtables = view.getUint16(kern.offset + 2);
    for (let s = 0; s < subtables && at + 6 <= end; s++) {
      const coverage = view.getUint16(at + 4);
      const format = coverage >> 8;
      const horizontal = (coverage & 1) !== 0;
      const minimum = (coverage & 2) !== 0;
      const crossStream = (coverage & 4) !== 0;
      const override = (coverage & 8) !== 0;
      // A subtable's 16-bit length overflows in large tables: the pairs
      // are counted from nPairs, as HarfBuzz does.
      const n = format === 0 ? view.getUint16(at + 6) : 0;
      const length = format === 0 ? 14 + n * 6 : view.getUint16(at + 2);
      if (format === 0 && horizontal && !minimum && !crossStream) {
        for (let i = 0; i < n; i++) {
          const p = at + 14 + i * 6;
          if (p + 6 > end) break;
          const key = view.getUint16(p) * 65536 + view.getUint16(p + 2);
          const value = view.getInt16(p + 4);
          pairs.set(key, override ? value : (pairs.get(key) ?? 0) + value);
        }
      }
      at += length;
    }
    return pairs.size > 0 ? pairs : undefined;
  } catch {
    // A table cut short: no kerning read from it.
    return undefined;
  }
}
