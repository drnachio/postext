// What a "defaults" review list (Design › Writing system) remembers of its
// last step between mounts: the application for Undo and its message, and
// the focus the next mount takes. Screen state, so it stays in the Sandbox
// while the reviews themselves live in postext/review (#1757).

import type { PostextConfig } from 'postext';

/** The message under the button: applied (how many changes) or undone
 *  (`partial`: some settings had been changed since and stayed). */
export type DefaultsStatus = { kind: 'applied'; count: number } | { kind: 'undone'; partial: boolean };

/** What the section remembers between mounts (while the author looks at
 *  another group of the panel): the last application, for Undo, and its
 *  message, tied to the book they were made in. */
export interface DefaultsMemory {
  /** The book (project, or preset and language, and load) on screen. */
  book: string;
  /** When it happened (ms). */
  at: number;
  status: DefaultsStatus;
  undo: { before: PostextConfig; after: PostextConfig } | null;
  /** Where the focus goes once the section is on screen: the message
   *  after Apply, Review after Undo. Both may change the typefaces, and
   *  the sandbox then puts its interface away until the fonts load: the
   *  section that takes the focus is a new mount. */
  focus?: DefaultsFocus;
}

export type DefaultsFocus = 'status' | 'review';

/** How long a remounted section still shows the message (and Undo): the
 *  application's for a while, the undo's for a few seconds. */
const APPLIED_LIFETIME = 10 * 60_000;
const UNDONE_LIFETIME = 10_000;

/** One review list's memory: the last application in a book, for Undo
 *  and its message, and the focus the next mount takes. */
export interface DefaultsMemoryStore {
  remember(entry: DefaultsMemory): void;
  forget(): void;
  /** The memory, if it belongs to `book` and has not lapsed. Asking for
   *  another book forgets it: Undo is offered only in the book the action
   *  ran on. */
  recall(book: string, now?: number): DefaultsMemory | null;
  /** The focus the memory asks for in `book`, taken once: a later mount
   *  (the author back from another group) leaves the focus where it is. */
  takeFocus(book: string, now?: number): DefaultsFocus | null;
  /** The section goes away with the focus on `target` (the interface put
   *  away while fonts load): the next mount takes it back. */
  keepFocus(target: DefaultsFocus): void;
}

export function createDefaultsMemory(): DefaultsMemoryStore {
  let memory: DefaultsMemory | null = null;
  const recall = (book: string, now = Date.now()): DefaultsMemory | null => {
    if (!memory) return null;
    const lifetime = memory.status.kind === 'applied' ? APPLIED_LIFETIME : UNDONE_LIFETIME;
    if (memory.book !== book || now - memory.at >= lifetime) memory = null;
    return memory;
  };
  return {
    remember: (entry) => { memory = entry; },
    forget: () => { memory = null; },
    recall,
    takeFocus: (book, now = Date.now()) => {
      const m = recall(book, now);
      if (!m?.focus) return null;
      memory = { ...m, focus: undefined };
      return m.focus;
    },
    keepFocus: (target) => {
      if (memory) memory = { ...memory, focus: target };
    },
  };
}
