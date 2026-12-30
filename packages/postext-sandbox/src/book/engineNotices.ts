// What the TypeScript engine laid out of a book while the native one was
// asked for (#2805): the whole session when its module did not load, else
// the chapters, covers and editions it did not take, each with the reason.
import { fallbackText, notedEngineFallbacks } from '../worker/engineFallback.js';
import { layoutEngine } from '../worker/layoutEngine.js';
import { composeBookMemo } from './compose.js';
import type { BookPlan, Chapter } from './types.js';

export interface EngineNotice {
  /** `book`: the book laid out as one document, as the HTML viewer does. */
  part: 'session' | 'chapter' | 'book' | 'cover' | 'edition';
  /** In the words of the engine. */
  reason: string;
  /** A chapter's position in the book, from 0. */
  chapter?: number;
  chapterId?: string;
  title?: string;
  /** The language of another edition. */
  locale?: string;
}

/** The client that notes the covers, which are laid out from several places. */
export const COVER_CLIENT = 'cover';
const EDITION_CLIENT = 'edition:';

/** Whether a client lays out another edition of the book (`editionStore.ts`). */
export const isEditionClient = (client: string): boolean => client.startsWith(EDITION_CLIENT);

/** The notices of the book on screen, or of the one being compiled. `plan`
 *  brings the reasons that the stored records keep. */
export function engineNotices(chapters: readonly Chapter[], plan?: BookPlan): EngineNotice[] {
  const engine = layoutEngine();
  if (!engine) return [];
  if (engine.engine === 'typescript') return engine.reason === undefined ? [] : [{ part: 'session', reason: engine.reason }];
  const notes = notedEngineFallbacks();
  const out: EngineNotice[] = [];
  const byText = new Map(notes.filter((n) => n.client !== COVER_CLIENT && !isEditionClient(n.client)).map((n) => [n.text, n.reason]));
  const noted = (markdown: string): string | undefined => (byText.size > 0 ? byText.get(fallbackText(markdown)) : undefined);
  chapters.forEach((c, chapter) => {
    const reason = noted(composeBookMemo(chapters, c.id).markdown) ?? plan?.byId[c.id]?.layout?.engineFallback;
    if (reason !== undefined) out.push({ part: 'chapter', reason, chapter, chapterId: c.id, title: c.title });
  });
  const whole = chapters.length > 1 ? noted(composeBookMemo(chapters).markdown) : undefined;
  if (whole !== undefined) out.push({ part: 'book', reason: whole });
  const cover = notes.find((n) => n.client === COVER_CLIENT);
  if (cover) out.push({ part: 'cover', reason: cover.reason });
  const editions = new Set<string>();
  for (const { client, reason } of notes) {
    if (!isEditionClient(client) || editions.has(client)) continue;
    editions.add(client);
    out.push({ part: 'edition', reason, locale: client.slice(client.lastIndexOf('|') + 1) });
  }
  return out;
}
