// When the PDF and EPUB tabs write a file on their own (#2028). They only
// regenerate on request, with two exceptions: the first file, once the store has
// hydrated, and the file of another book once it has been opened. A book
// switch (a row click, a `#recipe=…` link) first takes the file on screen
// down, so the old book's PDF and report are not kept over the new one,
// and a generation still running for the old book is dropped when it ends.
// Pure: the PDF and EPUB tabs run it, the tests drive it through a switch.

export interface AutoGenerateState {
  /** The book for which a file was requested. Ordinary edits keep this version. */
  generatedVersion: number | null;
  /** A switch has already taken the old file down. */
  switching: boolean;
}

export type AutoGenerateStep = 'none' | 'takeDown' | 'generate' | 'replace';

export const AUTO_GENERATE_INITIAL: AutoGenerateState = { generatedVersion: null, switching: false };

export interface AutoGenerateInput {
  storeReady: boolean;
  bookLoading: boolean;
  bookVersion: number;
}

/** A local import can start and finish in one render (#2822). In that
 *  case retire the old file and start the new generation together. */
export function autoGenerateStep(state: AutoGenerateState, input: AutoGenerateInput): { step: AutoGenerateStep; next: AutoGenerateState } {
  const replacing = state.generatedVersion !== null && state.generatedVersion !== input.bookVersion;
  if (input.bookLoading || (!input.storeReady && replacing)) {
    if (state.switching) return { step: 'none', next: state };
    return { step: 'takeDown', next: { generatedVersion: null, switching: true } };
  }
  if (!input.storeReady || state.generatedVersion === input.bookVersion) return { step: 'none', next: state };
  return {
    step: replacing ? 'replace' : 'generate',
    next: { generatedVersion: input.bookVersion, switching: false },
  };
}

/** Which generation may still put its file on screen: the latest one
 *  begun, until a take-down drops it. */
export class Generations {
  private seq = 0;

  begin(): number {
    return ++this.seq;
  }

  /** No generation begun so far may commit. */
  invalidate(): void {
    this.seq++;
  }

  isCurrent(id: number): boolean {
    return id === this.seq;
  }
}
