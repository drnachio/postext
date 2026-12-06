// A justified line of design text: its word spaces stretched to its room
// (EF-109; split out of textElement.ts).
import type { DesignTextRun } from '../richText.js';
import type { TextMeasure } from './text.js';

/** The spaces a justified line stretches: those CSS `word-spacing` widens
 *  (U+0020 and the no-break space U+00A0). */
const STRETCHABLE_SPACE_RE = /[ \u00A0]/g;
/** A line cut after each run of stretchable spaces. */
const WORD_WITH_SPACES_RE = /[^ \u00A0]+[ \u00A0]*|[ \u00A0]+/g;

export function stretchableSpaces(text: string): number {
  return text.match(STRETCHABLE_SPACE_RE)?.length ?? 0;
}

/**
 * A wrapped line justified to `width` (EF-109): its word spaces stretched
 * by the same amount so the line ends at the right edge of its room. The
 * line is cut into runs after every space, each run's width taking its
 * spaces' share of the stretch, so the canvas and PDF paint it by advancing
 * run by run; `wordSpacingPx` gives the HTML its `word-spacing`. Runs of
 * inline marks are cut the same way, keeping their fonts; a subscript and
 * a superscript set over each other are left whole. A line with no space
 * to stretch, or already as wide as its room, is returned as it is (its
 * trailing spaces dropped). The `lead` spaces a person typed where the
 * line begins (the editing layout, #1834) are no word spaces: they stand
 * in runs of their own, as wide as they are.
 */
export function justifyLine(
  line: { text: string; width: number; runs?: DesignTextRun[] },
  width: number,
  measure: TextMeasure,
  measureIn: (text: string, font: string) => number,
  font: string,
  lead = 0,
): { text: string; width: number; runs?: DesignTextRun[]; wordSpacingPx?: number } {
  // Trailing spaces (a plain wrapped line may keep them) are not stretched.
  let runs = line.runs;
  let text = line.text;
  let natural = line.width;
  if (!runs && /[ \u00A0]+$/.test(text)) {
    text = text.replace(/[ \u00A0]+$/, '');
    natural = measure(text);
  }
  const pieces: DesignTextRun[] = [];
  /** How many of the first pieces are the typed spaces the line begins with. */
  let held = 0;
  for (const r of runs ?? [{ text, fontString: font, width: natural }]) {
    let n = 0;
    while (held === pieces.length && n < lead && r.text[n] === ' ') n++;
    lead -= n;
    if (n === 0 || r.chip) {
      pieces.push(r);
    } else if (n === r.text.length) {
      pieces.push(r);
      held++;
    } else {
      const own = measureIn(r.text.slice(0, n), r.fontString);
      pieces.push({ ...r, text: r.text.slice(0, n), width: own }, { ...r, text: r.text.slice(n), width: r.width - own });
      held++;
    }
  }
  // A run the author oriented in vertical text is never cut at its spaces.
  const splittable = (i: number): boolean => i >= held && !pieces[i]!.stacked && !pieces[i - 1]?.stacked && !pieces[i]!.tcy && !pieces[i]!.orientation && !pieces[i]!.chip;
  let spaces = 0;
  pieces.forEach((r, i) => { if (splittable(i)) spaces += stretchableSpaces(r.text); });
  const room = width - natural;
  if (spaces === 0 || room <= 0.01) return runs ? line : { text, width: natural };
  const extra = room / spaces;
  const out: DesignTextRun[] = [];
  pieces.forEach((r, i) => {
    if (!splittable(i)) { out.push(r); return; }
    const words = r.text.match(WORD_WITH_SPACES_RE) ?? [r.text];
    let sum = 0;
    words.forEach((w, k) => {
      // The last piece keeps what kerning across the cuts leaves, so the
      // run as a whole advances as far as it did.
      const own = k < words.length - 1 ? measureIn(w, r.fontString) : r.width - sum;
      sum += own;
      out.push({ ...r, text: w, width: own + extra * stretchableSpaces(w) });
    });
  });
  runs = out;
  return { text, width: natural + room, runs, wordSpacingPx: extra };
}
