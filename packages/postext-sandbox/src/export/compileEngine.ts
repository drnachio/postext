// The native engine in a compilation (#2805): what the TypeScript engine
// laid out in its place, for the file's notes.
import { engineNotices, type EngineNotice } from '../book/engineNotices.js';
import type { Chapter } from '../book/types.js';

/** Gathers the notices after each version of the book is laid out: a
 *  later version of a chapter replaces the notes of the one before. */
export function engineNoticesOf(chapters: readonly Chapter[]) {
  const found = new Map<string, EngineNotice>();
  const gather = (): void => {
    for (const notice of engineNotices(chapters)) found.set(`${notice.part}|${notice.chapterId ?? ''}|${notice.reason}`, notice);
  };
  return {
    gather,
    /** For the compiled book; nothing when there are none. */
    result(): { engineFallbacks?: EngineNotice[] } {
      gather();
      return found.size > 0 ? { engineFallbacks: [...found.values()] } : {};
    },
  };
}
