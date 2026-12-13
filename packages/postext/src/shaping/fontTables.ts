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

/** A variation axis of a font file's `fvar` table: its tag and range. */
export interface VariationAxis {
  tag: string;
  min: number;
  default: number;
  max: number;
}

/** The variation axes of a font file's `fvar` table, with their ranges,
 *  in the table's order. */
export function variationAxisRanges(bytes: Uint8Array, tables: FontTables = fontTables(bytes)): VariationAxis[] {
  const out: VariationAxis[] = [];
  const fvar = tables.get('fvar');
  if (!fvar || fvar.at + 16 > bytes.byteLength) return out;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const first = fvar.at + view.getUint16(fvar.at + 4);
  const count = view.getUint16(fvar.at + 8);
  const size = view.getUint16(fvar.at + 10);
  for (let i = 0; i < count && first + i * size + 16 <= bytes.byteLength; i++) {
    const at = first + i * size;
    out.push({
      tag: String.fromCharCode(bytes[at]!, bytes[at + 1]!, bytes[at + 2]!, bytes[at + 3]!),
      min: view.getInt32(at + 4) / 65536,
      default: view.getInt32(at + 8) / 65536,
      max: view.getInt32(at + 12) / 65536,
    });
  }
  return out;
}

/** A named instance of a variable font (`fvar`): its name, as the `name`
 *  table gives it, and its coordinates by axis tag. */
export interface NamedInstance {
  name: string;
  coordinates: Record<string, number>;
}

/** The named instances of a font file's `fvar` table (#2015). */
export function namedInstances(bytes: Uint8Array, tables: FontTables = fontTables(bytes)): NamedInstance[] {
  const out: NamedInstance[] = [];
  const fvar = tables.get('fvar');
  if (!fvar || fvar.at + 16 > bytes.byteLength) return out;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const axes = variationAxisRanges(bytes, tables);
  const axesEnd = fvar.at + view.getUint16(fvar.at + 4) + view.getUint16(fvar.at + 8) * view.getUint16(fvar.at + 10);
  const count = view.getUint16(fvar.at + 12);
  const size = view.getUint16(fvar.at + 14);
  const names = nameStrings(bytes, tables);
  for (let i = 0; i < count; i++) {
    const at = axesEnd + i * size;
    if (at + 4 + axes.length * 4 > bytes.byteLength) break;
    const name = names.get(view.getUint16(at));
    if (!name) continue;
    const coordinates: Record<string, number> = {};
    axes.forEach((axis, k) => {
      coordinates[axis.tag] = view.getInt32(at + 4 + k * 4) / 65536;
    });
    out.push({ name, coordinates });
  }
  return out;
}

/** The strings of a font file's `name` table by name id: the Windows
 *  English (or first Windows) record, else the Macintosh Roman one. */
export function nameStrings(bytes: Uint8Array, tables: FontTables = fontTables(bytes)): Map<number, string> {
  const out = new Map<number, string>();
  const table = tables.get('name');
  if (!table || table.at + 6 > bytes.byteLength) return out;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const count = view.getUint16(table.at + 2);
  const strings = table.at + view.getUint16(table.at + 4);
  const rank = new Map<number, number>();
  for (let i = 0; i < count; i++) {
    const rec = table.at + 6 + i * 12;
    if (rec + 12 > bytes.byteLength) break;
    const platform = view.getUint16(rec);
    const language = view.getUint16(rec + 4);
    const id = view.getUint16(rec + 6);
    const length = view.getUint16(rec + 8);
    const offset = strings + view.getUint16(rec + 10);
    if (offset + length > bytes.byteLength) continue;
    const score = platform === 3 ? (language === 0x409 ? 3 : 2) : platform === 1 && language === 0 ? 1 : 0;
    if (score === 0 || (rank.get(id) ?? 0) >= score) continue;
    let text = '';
    if (platform === 3) for (let k = 0; k + 1 < length; k += 2) text += String.fromCharCode(view.getUint16(offset + k));
    else for (let k = 0; k < length; k++) text += String.fromCharCode(bytes[offset + k]!);
    rank.set(id, score);
    out.set(id, text);
  }
  return out;
}
