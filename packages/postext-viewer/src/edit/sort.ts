/**
 * The sorting of what a browser sends while a person writes (#1791), pure
 * so that it is tested without one. An editable element and an
 * `EditContext` say the same things in different events, and each browser
 * in its own order; what comes out of here is one list of edits: the
 * input's name, its text, and what it replaces (the selection, a range of
 * the mirrored block, or the text a composition has put so far).
 */
import type { CaretMove } from 'postext';

type Keys = Pick<KeyboardEvent, 'key' | 'altKey' | 'ctrlKey' | 'metaKey' | 'shiftKey'>;

/** A range of the mirrored block's text, in its characters. */
export interface MirrorRange {
  start: number;
  end: number;
}

/** An edit to tell, before its range is worked out on the pages. */
export interface Told {
  inputType: string;
  text?: string;
  dataTransfer?: DataTransfer | null;
  composing: boolean;
  /** What it replaces: the selection (with the unit of a delete), the
   *  text the composition has put so far, or a range of the mirror. */
  replaces: 'selection' | 'composition' | MirrorRange;
}

/** An input event, as much of it as the sorting reads. */
export interface InputFacts {
  inputType: string;
  data?: string | null;
  dataTransfer?: DataTransfer | null;
  /** Where the browser means it, when it is not the selection (a
   *  spelling correction, a text replacement). */
  target?: MirrorRange | null;
}

/** The format or the step of history a key asks for: no input event
 *  carries these in every browser. */
export function keyCommand(e: Keys, mac: boolean): 'formatBold' | 'formatItalic' | 'historyUndo' | 'historyRedo' | null {
  const mod = mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
  if (!mod || e.altKey) return null;
  switch (e.key.toLowerCase()) {
    case 'b': return e.shiftKey ? null : 'formatBold';
    case 'i': return e.shiftKey ? null : 'formatItalic';
    case 'z': return e.shiftKey ? 'historyRedo' : 'historyUndo';
    case 'y': return mac || e.shiftKey ? null : 'historyRedo';
    default: return null;
  }
}

/** The input Enter, Backspace and Delete stand for, for a browser that
 *  sends no input event for them (nothing before the caret to delete). */
export function keyInput(e: Keys, mac: boolean): string | null {
  if (e.key === 'Enter') return e.altKey || e.ctrlKey || e.metaKey ? null : e.shiftKey ? 'insertLineBreak' : 'insertParagraph';
  if (e.key !== 'Backspace' && e.key !== 'Delete') return null;
  const way = e.key === 'Backspace' ? 'Backward' : 'Forward';
  if (mac ? e.metaKey : false) return `deleteSoftLine${way}`;
  if (mac ? e.altKey : e.ctrlKey) return `deleteWord${way}`;
  return `deleteContent${way}`;
}

/** The moves of the caret that reach the far end of what a delete takes
 *  when nothing is selected; none for a delete of the selection only. */
export function deleteMoves(inputType: string): CaretMove[] {
  switch (inputType) {
    case 'deleteContentBackward': return ['previous'];
    case 'deleteContentForward': return ['next'];
    case 'deleteWordBackward': return ['previousWord'];
    case 'deleteWordForward': return ['nextWord'];
    case 'deleteSoftLineBackward': return ['lineStart'];
    case 'deleteSoftLineForward': return ['lineEnd'];
    case 'deleteHardLineBackward': return ['blockStart'];
    case 'deleteHardLineForward': return ['blockEnd'];
    case 'deleteEntireSoftLine': return ['lineStart', 'lineEnd'];
    default: return [];
  }
}

const KEYED = new Set(['formatBold', 'formatItalic', 'historyUndo', 'historyRedo']);

export interface Sorter {
  readonly composing: boolean;
  /** The text the composition holds now. */
  readonly composed: string;
  /** A key went down. `handled`: the key is the editor's and the browser
   *  does nothing more with it. `expect`: the input the key stands for,
   *  told by `expired` when no input event follows. */
  key(e: Keys & { isComposing?: boolean; keyCode?: number }): { told: Told[]; handled: boolean; expect: string | null };
  /** The task of the key ended without an input event for it. */
  expired(): Told[];
  beforeInput(e: InputFacts): Told[];
  /** Text arrived with no input event before it (an `EditContext`
   *  outside a composition: dictation, the emoji picker, a correction). */
  inserted(text: string, target: MirrorRange | null): Told[];
  compositionStart(): Told[];
  compositionUpdate(text: string): Told[];
  compositionEnd(text: string): Told[];
  /** The composition was ended from outside (the host refused it, the
   *  focus left): nothing more is told of it. */
  drop(): void;
}

export function createSorter(options: { mac: boolean; mode: () => 'steps' | 'commit' }): Sorter {
  let composing = false;
  let composed = '';
  /** A step of this composition was told: its end is told too. */
  let stepped = false;
  /** What the last key told by itself, so that the input event a browser
   *  sends for the same key is not told again. */
  let keyed: string | null = null;
  let expected: string | null = null;

  const text = (e: InputFacts): string | undefined => e.data ?? e.dataTransfer?.getData('text/plain') ?? undefined;

  return {
    get composing() {
      return composing;
    },
    get composed() {
      return composed;
    },
    key(e) {
      keyed = null;
      expected = null;
      // The keys of a composition are the IME's.
      if (composing || e.isComposing || e.keyCode === 229) return { told: [], handled: false, expect: null };
      const command = keyCommand(e, options.mac);
      if (command) {
        keyed = command;
        return { told: [{ inputType: command, composing: false, replaces: 'selection' }], handled: true, expect: null };
      }
      expected = keyInput(e, options.mac);
      return { told: [], handled: false, expect: expected };
    },
    expired() {
      keyed = null;
      const inputType = expected;
      expected = null;
      return inputType && !composing ? [{ inputType, composing: false, replaces: 'selection' }] : [];
    },
    beforeInput(e) {
      expected = null;
      const type = e.inputType;
      // A composition tells its own text in its own events.
      if (composing || type === 'insertCompositionText' || type === 'deleteCompositionText' || type === 'insertFromComposition') return [];
      if (KEYED.has(type)) {
        if (keyed === type) return [];
        return [{ inputType: type, composing: false, replaces: 'selection' }];
      }
      const replaces = e.target ?? 'selection';
      if (type === 'insertFromPaste' || type === 'insertFromDrop' || type === 'insertFromYank' || type === 'insertFromPasteAsQuotation') {
        return [{ inputType: type, ...(e.dataTransfer ? { dataTransfer: e.dataTransfer } : { text: e.data ?? '' }), composing: false, replaces }];
      }
      if (type === 'insertText' || type === 'insertReplacementText' || type === 'insertTranspose') {
        const given = text(e);
        if (!given) return [];
        return [{ inputType: type, text: given, composing: false, replaces }];
      }
      return [{ inputType: type, composing: false, replaces }];
    },
    inserted(given, target) {
      expected = null;
      if (composing || !given) return [];
      return [{ inputType: target ? 'insertReplacementText' : 'insertText', text: given, composing: false, replaces: target ?? 'selection' }];
    },
    compositionStart() {
      expected = null;
      composing = true;
      composed = '';
      stepped = false;
      return [];
    },
    compositionUpdate(given) {
      if (!composing) {
        // A browser that sends no start.
        composing = true;
        stepped = false;
      }
      const same = given === composed && stepped;
      composed = given;
      if (options.mode() !== 'steps' || same) return [];
      const first = !stepped;
      stepped = true;
      return [{ inputType: 'insertCompositionText', text: given, composing: true, replaces: first ? 'selection' : 'composition' }];
    },
    compositionEnd(given) {
      if (!composing) return [];
      composing = false;
      composed = '';
      if (stepped) {
        stepped = false;
        return [{ inputType: 'insertFromComposition', text: given, composing: false, replaces: 'composition' }];
      }
      return given ? [{ inputType: 'insertFromComposition', text: given, composing: false, replaces: 'selection' }] : [];
    },
    drop() {
      composing = false;
      composed = '';
      stepped = false;
      expected = null;
    },
  };
}
