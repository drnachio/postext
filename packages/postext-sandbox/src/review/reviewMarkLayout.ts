// How a suggestion is drawn over its text on a page, as a proofreader
// marks a proof: a deletion strikes its text through; a replacement
// strikes it and writes the new text in a tag above its last line; an
// insertion puts a caret (‸) at its point and the text that goes in in a
// tag above; a comment tints its text and sets a small flag at its end.
// The selected suggestion is drawn stronger. Tags that would run into
// each other are stacked upwards, and where there is no room, made
// smaller and shorter, so none hides another. Pure: page px in, shapes
// out (reviewMarks.ts draws them).

import type { SuggestionKind } from '../server/client.js';
import type { RangePiece } from './reviewGeometry.js';

export const REVIEW_COLOR = '#c2410c';
const TINT = 'rgba(194, 65, 12, 0.16)';
const TINT_SELECTED = 'rgba(194, 65, 12, 0.22)';
const TAG_GROUND = 'rgba(255, 255, 255, 0.94)';

/** One suggestion on one page. */
export interface MarkInput {
  kind: SuggestionKind;
  /** The text it brings in (a comment's words for a comment). */
  text: string;
  selected: boolean;
  pieces: readonly RangePiece[];
}

export type ReviewShape =
  | { type: 'rect'; x: number; y: number; width: number; height: number; fill: string }
  | { type: 'line'; x1: number; y1: number; x2: number; y2: number; width: number }
  | { type: 'caret'; x: number; y: number; size: number; width: number }
  | ReviewTag;

/** A tag with the text a suggestion brings in. */
export interface ReviewTag {
  type: 'tag';
  x: number;
  y: number;
  width: number;
  height: number;
  fontSize: number;
  text: string;
  selected: boolean;
}

/** The longest text a tag shows, and a shortened tag's. */
export const TAG_MAX_CHARS = 40;
const TAG_SHORT_CHARS = 12;
/** A character's width, as a share of the font size (a generous mean for
 *  a sans serif: a tag a little wide hides nothing more). */
const CHAR_EM = 0.58;
/** How many times a tag goes up a row before it is made smaller. */
const STACK_TRIES = 3;

/** `text` on one line, cut at `max` characters with an ellipsis. */
export function tagText(text: string, max = TAG_MAX_CHARS): string {
  const flat = text.replace(/\s+/g, ' ').trim();
  return flat.length <= max ? flat : `${flat.slice(0, max - 1).trimEnd()}…`;
}

const tagWidth = (text: string, fontSize: number) => text.length * fontSize * CHAR_EM + fontSize * 0.8;

/** The shapes of one suggestion, its tag not yet placed among the
 *  others (see {@link placeTags}). `unit`: a 600th of the page's width. */
export function markShapes(mark: MarkInput, unit: number): ReviewShape[] {
  const out: ReviewShape[] = [];
  const pieces = mark.pieces;
  const last = pieces[pieces.length - 1];
  if (!last) return out;
  const stroke = unit * (mark.selected ? 1.6 : 1);
  if (mark.selected && mark.kind !== 'insercion') {
    for (const p of pieces) out.push({ type: 'rect', x: p.x1, y: p.y, width: Math.max(1, p.x2 - p.x1), height: p.height, fill: TINT_SELECTED });
  }
  if (mark.kind === 'supresion' || mark.kind === 'sustitucion') {
    for (const p of pieces) {
      // Through the middle of the small letters.
      const y = p.baseline - p.height * 0.22;
      out.push({ type: 'line', x1: p.x1, y1: y, x2: Math.max(p.x2, p.x1 + 1), y2: y, width: stroke });
    }
  }
  if (mark.kind === 'comentario') {
    if (!mark.selected) for (const p of pieces) out.push({ type: 'rect', x: p.x1, y: p.y, width: Math.max(1, p.x2 - p.x1), height: p.height, fill: TINT });
    // A small flag on the end of the text.
    const size = Math.max(unit * 3, last.height * 0.28);
    out.push({ type: 'rect', x: last.x2 - size / 2, y: last.y - size / 2, width: size, height: size, fill: REVIEW_COLOR });
  }
  if (mark.kind === 'insercion') {
    // Under the baseline, among the descenders: clear of the line below.
    out.push({ type: 'caret', x: last.x1, y: last.baseline, size: Math.max(unit * 2.5, last.height * 0.2), width: stroke });
  }
  const text = mark.kind === 'sustitucion' || mark.kind === 'insercion' ? tagText(mark.text) : '';
  if (text) {
    // Between the line and the one before: from under the baseline of
    // that one (its descenders only) down to the top of this line's small
    // letters, so the tag hides no word of either.
    const height = Math.max(unit * 6, last.height * 0.55);
    const fontSize = height / 1.4;
    const x = mark.kind === 'insercion' ? last.x1 - fontSize * 0.4 : last.x1;
    out.push({ type: 'tag', x, y: last.baseline - last.height * 0.94, width: tagWidth(text, fontSize), height, fontSize, text, selected: mark.selected });
  }
  return out;
}

const overlaps = (a: ReviewTag, b: ReviewTag, pad: number) =>
  a.x < b.x + b.width + pad && b.x < a.x + a.width + pad && a.y < b.y + b.height + pad && b.y < a.y + a.height + pad;

/** The tags of a page, moved so that none covers another: inside the
 *  page across, stacked upwards where they meet, made smaller and shorter
 *  where stacking does not clear them. The selected one is placed first,
 *  so it keeps its place. */
export function placeTags(tags: readonly ReviewTag[], pageWidth: number): ReviewTag[] {
  const order = [...tags].sort((a, b) => Number(b.selected) - Number(a.selected) || a.y - b.y || a.x - b.x);
  const placed: ReviewTag[] = [];
  const pad = pageWidth / 600;
  const fit = (t: ReviewTag): ReviewTag => {
    const x = Math.max(0, Math.min(t.x, pageWidth - t.width));
    return { ...t, x, y: Math.max(0, t.y) };
  };
  for (const tag of order) {
    let t = fit(tag);
    for (let i = 0; i < STACK_TRIES && placed.some((p) => overlaps(t, p, pad)); i++) {
      const top = Math.min(...placed.filter((p) => overlaps(t, p, pad)).map((p) => p.y));
      t = fit({ ...t, y: top - t.height - pad });
    }
    if (placed.some((p) => overlaps(t, p, pad))) {
      const fontSize = tag.fontSize * 0.8;
      const text = tagText(tag.text, TAG_SHORT_CHARS);
      t = fit({ ...tag, fontSize, text, width: tagWidth(text, fontSize), height: fontSize * 1.4 });
    }
    placed.push(t);
  }
  return placed;
}

/** Every shape of a page's suggestions: the marks on the text first, the
 *  tags over them. */
export function pageShapes(marks: readonly MarkInput[], pageWidth: number): ReviewShape[] {
  const unit = pageWidth / 600;
  const shapes: ReviewShape[] = [];
  const tags: ReviewTag[] = [];
  // The selected one last, over the others.
  const ordered = [...marks].sort((a, b) => Number(a.selected) - Number(b.selected));
  for (const m of ordered) for (const s of markShapes(m, unit)) (s.type === 'tag' ? tags : shapes).push(s);
  return [...shapes, ...placeTags(tags, pageWidth)];
}

/** A tag's ground and ink. */
export const tagColors = (selected: boolean) => (selected ? { ground: REVIEW_COLOR, ink: '#ffffff' } : { ground: TAG_GROUND, ink: REVIEW_COLOR });
