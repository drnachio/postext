// What may leave this tab. An ephemeral book (a proofreader's, a reader's:
// storage/ephemeral.ts) is read and proofread here, and nowhere else: it is
// never copied into a book or a design kept in this browser, nor written
// to a file (a .postext, a PDF, an EPUB, a Word or InDesign file, a page,
// a chapter's Markdown…). `canTakeOut` decides; every door that copies or
// downloads asks it through `guardTakeOut`, whatever reaches it (a button,
// a menu, a shortcut, a WebMCP tool). Screenshots and copying selected
// text are not doors this can close, and it does not try.

import { isEphemeralId } from './ephemeral.js';

/** Whether the book `projectId` may be copied or downloaded: any but an
 *  ephemeral one. A sample on screen (no book named) may. */
export function canTakeOut(projectId: string | null | undefined): boolean {
  return !isEphemeralId(projectId);
}

/** What a refused copy or download throws: its message is the line the
 *  reader is shown. */
export class TakeOutRefused extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'TakeOutRefused';
  }
}

export interface TakeOutScreen {
  /** The book on screen (null for a sample). */
  book: () => string | null;
  /** The line that says no, in the interface's language. */
  refused: () => string;
  /** Show that line (a notice, the live region). */
  notify: (message: string) => void;
}

let screen: TakeOutScreen | null = null;

/** The Sandbox on the page says which book is on screen and how to say
 *  no. Returns the function that stops it. */
export function watchTakeOut(s: TakeOutScreen): () => void {
  screen = s;
  return () => { if (screen === s) screen = null; };
}

const FALLBACK = 'This book is for proofreading only: it cannot be copied or downloaded.';

/** Throws TakeOutRefused, after showing why, when the book `projectId`
 *  (the one on screen when left out) may not leave this tab. */
export function guardTakeOut(projectId?: string | null): void {
  const id = projectId === undefined ? screen?.book() ?? null : projectId;
  if (canTakeOut(id)) return;
  const message = screen?.refused() || FALLBACK;
  screen?.notify(message);
  throw new TakeOutRefused(message);
}

/** `guardTakeOut` for a door that stops quietly: false, the refusal shown,
 *  when the book may not leave. */
export function takeOutAllowed(projectId?: string | null): boolean {
  try {
    guardTakeOut(projectId);
    return true;
  } catch (err) {
    if (err instanceof TakeOutRefused) return false;
    throw err;
  }
}
