import type { ExerciseData } from './digital.js';
import type { ExerciseRecord, ExerciseSlot } from './record.js';
import type { ExerciseKind } from './types.js';

/** Where a host keeps the answers instead of `localStorage`: the same
 *  three calls, so `window.sessionStorage` would do. */
export interface ExerciseStore {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

/** A graded slot as an exercise stands. */
export interface ExerciseResultSlot {
  key: string;
  kind: ExerciseSlot['kind'];
  /** What the reader answered. */
  value: ExerciseValue;
  /** `true` right, `false` wrong, `null` not answered. */
  right: boolean | null;
  /** What it holds when its solution is shown. */
  solution: ExerciseValue;
}

/** What `onResult` (and the bubbling `postext:exercise` CustomEvent) hears
 *  (#1267, #2292): an exercise as it stands after `event`. `'open'` is its
 *  state when the script sets it up (a returning reader's answers), `'check'`
 *  a Check pressed (or, with instant checking, an answer changed), `'change'`
 *  a learner's answer edited before checking (including keyless outputs),
 *  `'reset'` Try again, `'solution'` its solution shown. */
export interface ExerciseResult {
  event: 'open' | 'check' | 'change' | 'reset' | 'solution';
  /** What its answers are kept under. */
  key: string;
  id: number;
  number: string;
  kind: ExerciseKind;
  style: string;
  anchor?: string;
  title?: string;
  /** True when the digital output omitted answer keys (`exercises.digital.keys: 'omit'`, #2292). */
  keyless?: boolean;
  /** Graded slots right, and graded slots (a word of a mark exercise not to
   *  be marked counts when it is marked), as the bar's score. */
  right: number;
  total: number;
  /** Checks of the attempt, and Try again used. */
  checks: number;
  resets: number;
  /** The answers stand checked (no change since the last check). */
  checked: boolean;
  /** The attempt takes no more answers: its checks spent, or its solution
   *  shown under limited checks. */
  locked: boolean;
  /** The graded slots (or all answerable slots in keyless mode), for a host
   *  that records or grades each answer. */
  slots: ExerciseResultSlot[];
}

/** External grading feedback applied from a host/server (#2292). */
export interface ExerciseFeedback {
  /** Per-slot verdict (`true` right, `false` wrong, `null` clear), keyed by
   *  slot key (e.g. `'g1'`, `'q1'`). */
  slots?: Record<string, boolean | null>;
  /** Optional score shown in the exercise bar. */
  right?: number;
  total?: number;
  /** Optional custom score message (overrides `{right} of {total}`). */
  message?: string;
}

/** Snapshot of one attached exercise's current learner answers (#2292). */
export interface ExerciseAnswersSnapshot {
  key: string;
  id: number;
  ordinal: number;
  number: string;
  kind: ExerciseKind;
  anchor?: string;
  values: Record<string, ExerciseValue>;
}

/** Public handle exposed on `window.PostextExercises` by the standalone
 *  script (and returned on the cleanup function's properties, #2292). */
export interface PostextExercisesHandle {
  /** Return every attached exercise's current answers keyed by exercise key. */
  getAnswers(): Record<string, ExerciseAnswersSnapshot>;
  /** Paint server-graded feedback (`✓`/`✗` and score) onto one exercise,
   *  matched by storage key, anchor, or numeric id. */
  applyFeedback(exercise: string | number, fb: ExerciseFeedback): boolean;
}

export interface AttachExercisesOptions {
  /** What the answers are kept under (with each exercise's anchor or id):
   *  a book and chapter, say. Default: the page's path. */
  storageKey?: string;
  /** Keep the answers in `localStorage`. Default: the document's
   *  `exercises.digital.persist`. */
  persist?: boolean;
  /** `'button'`: checked on demand; `'instant'`: as answered. Default: the
   *  document's `exercises.digital.check`. */
  check?: 'button' | 'instant';
  /** The exercise data, for a host that patches the pages and so holds
   *  it itself (`HtmlRenderIndex.exercises`); otherwise read from the
   *  `script.pt-exercises` elements under the root. */
  data?: ExerciseData;
  /** Where the answers are kept, in place of `localStorage` (#1267). With
   *  a store the answers are kept unless `persist` is `false`. */
  store?: ExerciseStore;
  /** Called as each exercise is set up and after each check, fresh start
   *  and solution shown (#1267). */
  onResult?: (result: ExerciseResult) => void;
}

/** What a reader answered in a slot: text typed, the options ticked
 *  (1-based), a true/false (1 or 2), a mark, a right item of a match, the
 *  ends of the words found in a word search (`r,c-r,c`). */
export type ExerciseValue = string | number | number[] | boolean | string[] | null | undefined;

export interface ExerciseRuntimeApi {
  normalizeAnswer(text: string): string;
  isGraded(slot: ExerciseSlot, record: Pick<ExerciseRecord, 'kind'>): boolean;
  checkSlot(slot: ExerciseSlot, value: ExerciseValue, record: Pick<ExerciseRecord, 'kind'>, trueFalse?: [string, string]): boolean | null;
  solutionValue(slot: ExerciseSlot, record: Pick<ExerciseRecord, 'kind'>, trueFalse?: [string, string]): ExerciseValue;
  actionsOf(record: Pick<ExerciseRecord, 'kind' | 'slots' | 'key' | 'solution'>): { check: boolean; solution: boolean; reset: boolean };
  pointsOf(record: Pick<ExerciseRecord, 'kind' | 'slots'>): number;
  attach(root: Element | ShadowRoot | Document, options?: AttachExercisesOptions): (() => void) & PostextExercisesHandle;
}
