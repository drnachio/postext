import { engineNotices, type EngineNotice } from '../../book/engineNotices.js';
import type { SandboxToolHost } from '../host.js';

/** The notices as the tools answer them, chapters from 1. */
export function engineFallbackAnswer(notices: readonly EngineNotice[] | undefined): { engineFallbacks?: Record<string, unknown>[] } {
  if (!notices?.length) return {};
  return {
    engineFallbacks: notices.map(({ part, reason, chapter, title, locale }) => ({
      part, ...(chapter !== undefined ? { chapter: chapter + 1, title } : {}), ...(locale ? { language: locale } : {}), reason,
    })),
  };
}

/** What the TypeScript engine laid out of the book on screen while the
 *  native one was asked for (#2805), for the answer of an export. */
export function engineFallbacksOnScreen({ store }: SandboxToolHost): ReturnType<typeof engineFallbackAnswer> {
  const s = store.getSnapshot();
  return engineFallbackAnswer(engineNotices(s.chapters, store.getPlan(s)));
}
