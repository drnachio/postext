// The few tables of a TrueType or OpenType file the font-file measurer
// reads itself (#1944): the vertical metrics it answers the font box with
// and the variation axes it sets.

/** Where each table of the file's first face starts, by tag. */
export type FontTables = ReadonlyMap<string, { at: number; length: number }>;

/** The table directory of `bytes` (a collection's first face). */
export function fontTables(bytes: Uint8Array): FontTables {
  const tables = new Map<string, { at: number; length: number }>();
  if (bytes.byteLength < 12) return tables;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let base = 0;
  if (view.getUint32(0) === 0x74746366 /* ttcf */) {
    if (bytes.byteLength < 16) return tables;
    base = view.getUint32(12);
    if (base + 12 > bytes.byteLength) return tables;
  }
  const count = view.getUint16(base + 4);
  for (let i = 0; i < count && base + 12 + i * 16 + 16 <= bytes.byteLength; i++) {
    const record = base + 12 + i * 16;
    const tag = String.fromCharCode(bytes[record]!, bytes[record + 1]!, bytes[record + 2]!, bytes[record + 3]!);
    tables.set(tag, { at: view.getUint32(record + 8), length: view.getUint32(record + 12) });
  }
  return tables;
}

/** `hhea` ascender and descender of a font file, in font units. */
export function hheaMetrics(bytes: Uint8Array, tables: FontTables = fontTables(bytes)): { ascender: number; descender: number } | undefined {
  const hhea = tables.get('hhea');
  if (!hhea || hhea.at + 8 > bytes.byteLength) return undefined;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return { ascender: view.getInt16(hhea.at + 4), descender: -view.getInt16(hhea.at + 6) };
}

/** The tags of the variation axes of a font file's `fvar` table. */
export function variationAxes(bytes: Uint8Array, tables: FontTables = fontTables(bytes)): Set<string> {
  const axes = new Set<string>();
  const fvar = tables.get('fvar');
  if (!fvar || fvar.at + 16 > bytes.byteLength) return axes;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const first = fvar.at + view.getUint16(fvar.at + 4);
  const count = view.getUint16(fvar.at + 8);
  const size = view.getUint16(fvar.at + 10);
  for (let i = 0; i < count && first + i * size + 4 <= bytes.byteLength; i++) {
    const at = first + i * size;
    axes.add(String.fromCharCode(bytes[at]!, bytes[at + 1]!, bytes[at + 2]!, bytes[at + 3]!));
  }
  return axes;
}
