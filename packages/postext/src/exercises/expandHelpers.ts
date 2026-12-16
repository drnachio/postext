import type { ContentBlock } from '../parse/index.js';
import type { CalloutStyleConfig, ChipStyleConfig, DigitSystem, HeadingCounters, OutlineEntry, ParagraphStyleConfig } from '../types.js';
import type { ExerciseSettings } from '../defaults/boxes/exercises.js';
import type { ExerciseIssue } from './types.js';
import type { ContainerRooms } from './containers.js';
import type { ExerciseRecord } from './record.js';
import type { ContentWarning } from '../vdt.js';
import type { RawOverlayExercise } from './overlay.js';

/** What the expansion needs from the document. */
export interface ExpandContext {
  settings: ExerciseSettings;
  /** The document's locale and digits. */
  locale?: string;
  digits?: DigitSystem;
  /** Heading counters before the document (a book's earlier chapters). */
  headings?: HeadingCounters;
  /** Exercise counters carried from earlier chapters, by counter name. */
  counters?: Record<string, number>;
  /** The size of the text, points, the room across a column, and the page's
   *  dots per inch, at which a drawn text is measured (#2208). */
  bodySizePt: number;
  lineHeightPt: number;
  measurePt: number;
  dpi?: number;
  /** A right-to-left document (its designs are mirrored). */
  rtl?: boolean;
  /** A vertical page (縦組み): items are numbered ①, ②. */
  vertical?: boolean;
  /** The text's font family: drawn letters (grids, matching) use it. */
  bodyFont?: string;
  /** Ids of the configured box styles (a style's `box` must name one). */
  boxIds: ReadonlySet<string>;
  /** What the boxes and groups around a fence take from its room (#2206). */
  rooms?: ContainerRooms;
  /** The book's outline, whose `exercise` entries a
   *  `:::solutions{scope="book"}` prints (#1229). */
  outline?: readonly OutlineEntry[];
  /** Laid out for editing: an empty exercise part keeps a caret (#1863), a forced break its line (#1867). */
  editing?: boolean;
}

export interface ExerciseExpansion {
  blocks: ContentBlock[];
  /** Whether any print exercise or solutions block was set. */
  wrapped: boolean;
  boxes: CalloutStyleConfig[];
  paragraphStyles: ParagraphStyleConfig[];
  chipStyles: ChipStyleConfig[];
  records: ExerciseRecord[];
  /** Composed-page overlay exercises waiting for their `::::page` frames to
   *  lay out (`:::exercise{overlay}`, #2291). */
  overlays: RawOverlayExercise[];
  /** Warnings from misplaced overlay exercises (`overlayOutsideComposedPage`). */
  overlayWarnings: ContentWarning[];
  issues: ExerciseIssue[];
  /** The counters after the document, for the next chapter. */
  counters: Record<string, number>;
}

/** The words of `text` (start and end), as the language divides them:
 *  `Intl.Segmenter` where the runtime has it (Chinese and Japanese words
 *  too), else runs of letters and digits. */
export function wordRanges(text: string, locale?: string): Array<[number, number]> {
  const out: Array<[number, number]> = [];
  const Segmenter = (Intl as unknown as { Segmenter?: new (l?: string, o?: { granularity: 'word' }) => { segment(t: string): Iterable<{ index: number; segment: string; isWordLike?: boolean }> } }).Segmenter;
  if (Segmenter) {
    for (const s of new Segmenter(locale, { granularity: 'word' }).segment(text)) if (s.isWordLike) out.push([s.index, s.index + s.segment.length]);
    return out;
  }
  const re = /[\p{L}\p{N}][\p{L}\p{N}\p{M}'\u2019-]*/gu;
  for (let m = re.exec(text); m; m = re.exec(text)) out.push([m.index, m.index + m[0].length]);
  return out;
}

/** A length in points, `em` read against `sizePt`. */
export function dimPt(d: { value: number; unit: string }, sizePt: number): number {
  switch (d.unit) {
    case 'pt': return d.value;
    case 'mm': return (d.value / 25.4) * 72;
    case 'cm': return (d.value / 2.54) * 72;
    case 'in': return d.value * 72;
    case 'px': return d.value * 0.75;
    default: return d.value * sizePt;
  }
}
