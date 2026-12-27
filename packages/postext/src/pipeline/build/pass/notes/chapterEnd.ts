// Notes collected at the end of a chapter (`footnotes.placement:
// 'chapterEnd'`), once placed: moved down to their column's foot and ruled.
// Split out of notes.ts.
import { trueBottom } from '../../../floats/floatSlots.js';
import { uncapBand } from '../../../columns/bandCaps.js';
import { createBoundingBox } from '../../../../vdt.js';
import { standsAsMade } from '../../passMade.js';
import type { NotesDeps } from '../notes.js';

/** What createChapterEndNotes takes from the pass and its notes. */
export interface ChapterEndNotesDeps extends Pick<NotesDeps, 'doc' | 'resolved' | 'bodyStyle' | 'uncappedBottoms'> {
  noteRulePx: number;
  noteSpaceBelowRulePx: number;
}

export function createChapterEndNotes(deps: ChapterEndNotesDeps) {
  const { doc, resolved, bodyStyle, uncappedBottoms, noteRulePx, noteSpaceBelowRulePx } = deps;
  /** `chapterEnd`: move the run of note paragraphs that closes a column
   *  down to the column's true foot (under a band cap's cut, above any
   *  bottom float band). */
  const dropChapterEndNotes = (): void => {
    for (const page of doc.pages) {
      // A page kept from the build before has its notes where they go.
      if (standsAsMade(page)) continue;
      for (const col of page.columns) {
        const blocks = col.blocks;
        let first = blocks.length;
        while (first > 0 && blocks[first - 1]!.footnoteNote !== undefined) first--;
        if (first === blocks.length) continue;
        const run = blocks.slice(first);
        const last = run[run.length - 1]!;
        const lastLine = last.lines[last.lines.length - 1];
        const foot = lastLine ? lastLine.bbox.y + lastLine.bbox.height : last.bbox.y + last.bbox.height;
        const d = trueBottom(col, uncappedBottoms) - foot;
        if (d < 0.5) continue;
        // A column of a band cut level (the closing band's trailing cap)
        // takes its true foot back: the notes stand under the cut, and the
        // column's box must still hold them, or the renderers clip them
        // and the cap reads as one that ran past its cut and is dropped,
        // leaving the band uneven (#1363). Its text stays where the cut
        // set it.
        if (uncappedBottoms.has(col)) uncapBand([col], uncappedBottoms);
        for (const b of run) {
          b.bbox = createBoundingBox(b.bbox.x, b.bbox.y + d, b.bbox.width, b.bbox.height);
          for (const line of b.lines) {
            line.bbox = createBoundingBox(line.bbox.x, line.bbox.y + d, line.bbox.width, line.bbox.height);
            line.baseline += d;
          }
        }
      }
    }
  };
  /** `chapterEnd`: the separator rule over the notes of each column, set
   *  in the space above them (`spaceBelowRule` over the first note). */
  const ruleChapterEndNotes = (): void => {
    const sep = resolved.footnotes.separator;
    if (!sep.enabled || sep.width <= 0 || noteRulePx <= 0) return;
    const color = sep.color?.hex ?? resolved.footnotes.color?.hex ?? bodyStyle.color;
    for (const page of doc.pages) {
      if (standsAsMade(page)) continue;
      for (const col of page.columns) {
        const at = col.blocks.findIndex((b, i) => b.footnoteNote !== undefined && col.blocks[i - 1]?.footnoteNote === undefined);
        if (at < 0) continue;
        const notes = col.blocks.slice(at).filter((b) => b.footnoteNote !== undefined);
        const firstLine = notes[0]!.lines[0];
        if (!firstLine) continue;
        const top = firstLine.bbox.y - noteSpaceBelowRulePx - noteRulePx;
        const last = notes[notes.length - 1]!;
        (page.footnoteAreas ??= []).push({
          columnIndex: col.index,
          bbox: createBoundingBox(col.bbox.x, top, col.bbox.width, last.bbox.y + last.bbox.height - top),
          noteIds: notes.map((b) => b.footnoteNote!),
          rule: { x: col.bbox.x, y: top + noteRulePx / 2, width: col.bbox.width * sep.width, lineWidthPx: noteRulePx, color },
        });
      }
    }
  };
  return { dropChapterEndNotes, ruleChapterEndNotes };
}
