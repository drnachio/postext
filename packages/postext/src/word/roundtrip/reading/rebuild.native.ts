// The editor API keeps sets and per-character styles. Across the
// session boundary each style run travels once, by its UTF-16 end.
import { SessionError } from '../../../session/index.js';
import { unpackExportMap, type StoredMap } from '../../anchors/exportMap.js';
import { DocxReadError } from '../../docxRead/parts.js';
import { writeWord } from '../../session.js';
import type { DocxBook, RebuiltMap } from './rebuildTypes.js';
export type { DocxBook, RebuiltMap } from './rebuildTypes.js';

interface Recovery {
  map: StoredMap;
  looks: Record<string, [number, string][]>;
  furniture: Record<string, number>;
  unplaced: string[];
  foreign: string[];
  lost: string[];
  notes: RebuiltMap['notes'];
}

/** Recover a lost review map from the current manuscript. Returns
 *  undefined if the map survived or the file cannot be matched. */
export async function rebuildExportMap(bytes: Uint8Array, book: DocxBook): Promise<RebuiltMap | undefined> {
  let reply: Recovery | null;
  try {
    reply = await writeWord<Recovery | null>({ ...book, date: '1980-01-01T00:00:00.000Z' }, 'wordRebuild', bytes);
  } catch (error) {
    if (!(error instanceof SessionError)) throw error;
    throw new DocxReadError(error.message);
  }
  if (!reply) return undefined;
  const looks = new Map<string, string[]>();
  for (const [id, runs] of Object.entries(reply.looks)) {
    const styles: string[] = [];
    for (const [end, style] of runs) {
      const start = styles.length;
      styles.length = end;
      styles.fill(style, start);
    }
    looks.set(id, styles);
  }
  return {
    map: unpackExportMap(reply.map), looks,
    furniture: new Map(Object.entries(reply.furniture)),
    unplaced: new Set(reply.unplaced), foreign: new Set(reply.foreign), lost: new Set(reply.lost),
    notes: reply.notes,
  };
}
