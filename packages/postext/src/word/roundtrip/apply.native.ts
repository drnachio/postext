// The return trip uses the same Word reader and merge as the Rust SDK.
// The project filenames are private. The reader matches editor ids separately.
import type { DocxEditResult, DocxEditSource } from './types.js';
import type { RebuiltMap } from './reading/rebuild.js';
import { setField, type TextTarget } from './fields/targets.js';
import { packExportMap } from '../anchors/exportMap.js';
import { DocxReadError } from '../docxRead/parts.js';
import { readyLayoutEngine } from '../../knuthPlass/wasm/engine.js';
import { SessionError, SessionLibrary } from '../../session/index.js';
import { sourceFiles } from '../../session/manuscript.js';

type Update = TextTarget & { text: string };
type Review = Omit<DocxEditResult, 'chapters' | 'resources'> & {
  updates: Update[];
  rebuilt?: boolean;
};

// The public map associates one style with each UTF-16 unit. Send each
// run once, even in a chapter with thousands of identical entries.
function ranges(looks: string[]): [number, string][] {
  const runs: [number, string][] = [];
  for (let i = 0; i < looks.length; ++i) {
    if (i + 1 === looks.length || looks[i] !== looks[i + 1]) runs.push([i + 1, looks[i]!]);
  }
  return runs;
}

function restored(given: RebuiltMap) {
  return new TextEncoder().encode(JSON.stringify({
    map: packExportMap(given.map), looks: Object.fromEntries(Array.from(given.looks, ([id, styles]) => [id, ranges(styles)])),
    furniture: Object.fromEntries(given.furniture),
    unplaced: [...given.unplaced], lost: [...given.lost], foreign: [...given.foreign],
    otherWriter: given.notes.some(n => n.code === 'writer-changed'),
  }));
}

/** Apply a returned review without replacing the editor's open book. */
export function applyDocxEdits(bytes: Uint8Array, current: DocxEditSource, options: { rebuilt?: RebuiltMap } = {}): DocxEditResult {
  const instance = readyLayoutEngine();
  if (!instance) throw new DocxReadError('postext: Word review needs the loaded layout engine');
  const session = new SessionLibrary(instance.exports).session();
  try {
    const { rebuilt } = options;
    if (rebuilt) session.request('file', { name: 'review/rebuilt.json' }, restored(rebuilt));
    session.openProject(sourceFiles(current, 'Review')());
    const ids = current.chapters.map(c => c.id);
    const { updates, rebuilt: used, ...review } = session.request<Review>('wordReview', { ids, rebuilt: !!rebuilt }, bytes);
    const chapters = current.chapters.map(c => ({ ...c }));
    let resources: DocxEditSource['resources'];
    for (const change of updates) {
      if (change.kind === 'markdown') {
        chapters[change.chapter]!.markdown = change.text;
      } else {
        resources ??= JSON.parse(JSON.stringify(current.resources ?? [])) as NonNullable<DocxEditSource['resources']>;
        const resource = resources.find(r => r.id === change.resourceId);
        if (!resource) throw new DocxReadError('missing review resource');
        setField(resource, change, change.text);
      }
    }
    return {
      ...review, chapters, ...(resources ? { resources } : {}),
      ...(used && rebuilt ? { notes: rebuilt.notes } : {}),
    };
  } catch (error) {
    if (!(error instanceof SessionError)) throw error;
    if (error.message.includes('missing Postext export map')) throw new DocxReadError('no postext export map');
    throw new DocxReadError(error.message);
  } finally {
    session.close();
  }
}
