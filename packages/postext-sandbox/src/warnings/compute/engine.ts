import type { EngineNotice } from '../../book/engineNotices.js';
import type { Warning } from '../types.js';

/** The Checks-panel entries of what the TypeScript engine laid out while
 *  the native one was asked for (#2805). They point at no place in the
 *  text: a chapter's names its chapter. */
export function engineWarnings(notices: readonly EngineNotice[]): Warning[] {
  return notices.map(({ part, reason, chapter, chapterId, locale }): Warning => ({
    id: `engine-${[part, chapterId, locale].filter(Boolean).join('-')}`,
    payload: { kind: 'engineFallback', part, reason, ...(locale ? { locale } : {}) },
    ...(chapterId !== undefined ? { chapterId, chapterIndex: chapter } : {}),
  }));
}
