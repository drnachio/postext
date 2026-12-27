// The notes of the columns set in the room the flow reserved for them, once
// the pass is placed. Split out of notes.ts.
import type { MeasuredContentBlock } from '../../../blocks/measureContentBlock.js';
import type { BlockStyle } from '../../../styles.js';
import { lineBaselineOffset } from '../../../../measure/vertical.js';
import { type VDTColumn, type VDTPage, createBoundingBox, createVDTBlock } from '../../../../vdt.js';
import { resetLinePositions } from '../../../blocks/placement.js';
import { applyStyleAttrs } from '../../../blocks/buildHelpers.js';
import { raggedLooseLines } from '../../../text/raggedLines.js';
import { resolvedDirection } from '../../../config.js';
import { standsAsMade } from '../../passMade.js';
import type { NotesDeps } from '../notes.js';
import type { NotePiece } from './continuation.js';

/** The notes of a column: ids in order, and the room reserved for them,
 *  one slot per reservation (page coordinates). */
export interface ColumnNotes { ids: string[]; pieces?: Map<string, NotePiece>; slots: { top: number; height: number; ids: string[] }[] }

/** What createNoteSetting takes from the pass and its notes. */
export interface NoteSettingDeps extends Pick<NotesDeps, 'doc' | 'resolved'> {
  noteStyle: BlockStyle;
  noteSpaceAbovePx: number;
  noteRulePx: number;
  noteHeadPx: number;
  noteGapPx: number;
  measureNote: (id: string, width: number) => MeasuredContentBlock | null;
  columnNotesOf: Map<VDTColumn, ColumnNotes>;
  columnOfNotes: Map<VDTColumn, VDTPage>;
  noteAnchor: Map<string, number>;
}

export function createNoteSetting(deps: NoteSettingDeps) {
  const { doc, resolved, noteStyle, noteSpaceAbovePx, noteRulePx, noteHeadPx, noteGapPx, measureNote, columnNotesOf, columnOfNotes, noteAnchor } = deps;
  /** Set the notes in the room reserved for them: the reservations of a
   *  column that touch (the usual case) make one stack in citation order
   *  under the separator; a float band set between two leaves each its own
   *  room. */
  const setColumnNotes = (): void => {
    for (const [col, entry] of columnNotesOf) {
      const page = columnOfNotes.get(col)!;
      // A page kept from the build before has its notes (#1639).
      if (standsAsMade(page)) continue;
      const regions: { top: number; bottom: number; ids: string[] }[] = [];
      for (const slot of entry.slots) {
        const last = regions[regions.length - 1];
        if (last && Math.abs(slot.top + slot.height - last.top) < 0.5) {
          last.top = slot.top;
          last.ids.push(...slot.ids);
        } else {
          regions.push({ top: slot.top, bottom: slot.top + slot.height, ids: [...slot.ids] });
        }
      }
      const x = col.bbox.x;
      const width = col.bbox.width;
      regions.forEach((region, r) => {
        let y = region.top;
        if (r === 0) {
          const sep = resolved.footnotes.separator;
          const rule = sep.enabled && sep.width > 0 && noteRulePx > 0
            ? {
                x,
                y: y + noteSpaceAbovePx + noteRulePx / 2,
                width: width * sep.width,
                lineWidthPx: noteRulePx,
                color: sep.color?.hex ?? noteStyle.color,
              }
            : undefined;
          (page.footnoteAreas ??= []).push({
            columnIndex: col.index,
            bbox: createBoundingBox(x, region.top, width, region.bottom - region.top),
            noteIds: entry.ids,
            ...(rule ? { rule } : {}),
          });
          y += noteHeadPx;
        }
        region.ids.forEach((id, i) => {
          if (r > 0 || i > 0) y += noteGapPx;
          const piece = entry.pieces?.get(id);
          const m = measureNote(id, piece?.width ?? width);
          if (!m) return;
          const name = piece?.from ? `fnc-${piece.from}-${id}` : `fn-${id}`;
          const blk = createVDTBlock(name, 'paragraph', noteStyle.fontString, noteStyle.color, noteStyle.textAlign);
          applyStyleAttrs(blk, noteStyle);
          // The tracking the note was measured with (a runt taken up by
          // setting it one line shorter, #662): painted with it too.
          if (m.letterSpacingPx !== undefined) blk.letterSpacing = m.letterSpacingPx;
          if (m.runtTracking !== undefined) blk.runtFix = { tracking: m.runtTracking };
          const lines = piece ? m.measured.lines.slice(piece.from, piece.end) : m.measured.lines;
          // Subtracting a far-away measured row from its baseline can lose
          // precision. Translate the font axis once at its actual position.
          const axis = piece && lineBaselineOffset(noteStyle.lineHeightPx, noteStyle.fontString);
          blk.lines = resetLinePositions(raggedLooseLines(lines, noteStyle.textAlign), noteStyle.lineHeightPx).map((line) => ({
            ...line,
            bbox: createBoundingBox(line.bbox.x + x, line.bbox.y + y, line.bbox.width, line.bbox.height),
            ...(line.measure ? { measure: { ...line.measure, x: line.measure.x + x } } : {}),
            baseline: axis === undefined ? line.baseline + y : (line.bbox.y + y) + axis,
          }));
          const h = blk.lines.length * noteStyle.lineHeightPx;
          blk.bbox = createBoundingBox(x, y, width, h);
          blk.pageIndex = page.index;
          blk.columnIndex = col.index;
          blk.contentIndex = noteAnchor.get(id) ?? 0;
          blk.footnoteNote = id;
          if (m.contentBlock.direction !== undefined && m.contentBlock.direction !== resolvedDirection(resolved)) blk.direction = m.contentBlock.direction;
          blk.dirty = false;
          blk.snappedToGrid = false;
          if (blk.lines.length > 0) {
            blk.sourceStart = blk.lines[0]!.sourceStart;
            blk.sourceEnd = blk.lines[blk.lines.length - 1]!.sourceEnd;
          }
          blk.sourceMap = m.absoluteSourceMap;
          blk.plainPrefixLen = m.prefixLen;
          (page.floats ??= []).push(blk);
          doc.blocks.push(blk);
          y += h;
        });
      });
    }
  };
  return { setColumnNotes };
}
