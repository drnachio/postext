/**
 * `decorationOverlap` (#2276): the texts of a composed page's decoration
 * (a running label, a folio, a caption set by the template) against the ink
 * of its frames, once the frames hold their content. A frame that grows with
 * its text (`height: 'auto'`) reaches a label only when the text gets there,
 * so the check reads the laid page, not the template.
 *
 * A pair (decoration text element, frame) is reported when the element's
 * lines meet:
 * - the frame's text (its lines, captions, tab and title), whichever is
 *   painted on top: two texts over each other read as neither;
 * - the frame's opaque ink (a fill, a picture) when the decoration text is
 *   painted under the frame (no `over`, the frame at layer 0 or up): the
 *   label is hidden. A text painted `over` a card or a photo is a label on
 *   it by design.
 *
 * The frame's ink is put on the sheet as `overlapChecks` reads it (its
 * matrix, its clip when its content overflows, then the page's flow), with
 * the same thresholds (`MIN_DEPTH_MM`, `MIN_AREA_MM2`). `overlap: 'allow'`
 * on the decoration text element or on the frame leaves the pair out. Pure.
 */
import type { VDTFrame, VDTBlock, VDTPage, VDTDesignSlot, VDTDesignTextBlock, ContentWarning } from '../../vdt.js';
import { flowRectToPage, pageIsMirrored, pageIsVertical } from '../../vdt/flowFrames.js';
import { frameMatrix, frameClips, frameContentRect } from '../paint.js';
import type { Rect } from '../geometry.js';
import { MM_PER_IN, MIN_DEPTH_MM, MIN_AREA_MM2, type Ink, type PictureShapes, intersect, mapRect, frameInk, unionArea, r1, designTextInk } from './ink.js';
import { inkCuts } from './moves.js';

/** A frame of the page (or of either page of a spread) with its blocks. */
export interface DecorationFrame {
  frame: VDTFrame;
  blocks: readonly VDTBlock[];
  /** The page that holds the frame: the warning's page, and the flow its
   *  blocks are laid in. */
  page: VDTPage;
  /** Where that page starts on the sheet the decoration is laid on (a
   *  spread's right page: the left page's width), px. */
  dx: number;
}

export interface DecorationOverlapInput {
  /** The template laid: its id, and its frames' `overlap`. */
  template: { id: string; frames: readonly { name: string; overlap?: 'allow' | 'check' }[] };
  /** The decoration as laid on the sheet (a spread's, before its cut). */
  decoration: VDTDesignSlot | undefined;
  frames: readonly DecorationFrame[];
  /** Decoration text elements set `overlap: 'allow'`, by id. */
  allowElements: ReadonlySet<string>;
  dpi: number;
  fenceIndex: number;
  locale?: string;
}

/** Up to 40 characters of `words`, spaces folded. */
const first40 = (words: readonly string[]): string => words.join(' ').trim().replace(/\s+/g, ' ').slice(0, 40);

/** The `decorationOverlap` warnings of one composed page or spread. */
export function decorationOverlapChecks(input: DecorationOverlapInput): ContentWarning[] {
  const texts = (input.decoration?.blocks ?? []).filter((b): b is VDTDesignTextBlock => b.kind === 'text' && b.elementId !== undefined && !input.allowElements.has(b.elementId));
  if (texts.length === 0) return [];
  const mmPx = input.dpi / MM_PER_IN;
  const depth = MIN_DEPTH_MM * mmPx;
  /** Each decoration text element: its lines' ink, whether it is painted
   *  over the frames, its pointer. */
  const elements = new Map<string, { ink: Ink[]; over: boolean; path?: string }>();
  for (const b of texts) {
    let el = elements.get(b.elementId!);
    if (!el) {
      el = { ink: [], over: false, ...(b.configPath !== undefined ? { path: b.configPath } : {}) };
      elements.set(b.elementId!, el);
    }
    el.ink.push(...designTextInk(b));
    if (b.over) el.over = true;
  }
  const allowFrames = new Set(input.template.frames.filter((f) => f.overlap === 'allow').map((f) => f.name));
  const warnings: ContentWarning[] = [];
  for (const { frame: f, blocks, page, dx } of input.frames) {
    if (f.collapsed || f.facingBlocks || blocks.length === 0) continue;
    if (allowFrames.has(f.name) || (f.repeat !== undefined && allowFrames.has(f.repeat.frame))) continue;
    const m = frameMatrix(f);
    const clip = frameClips(f) ? frameContentRect(f) : undefined;
    const onSheet = (r: Rect): Rect | undefined => {
      const cut = clip ? intersect(r, clip) : r;
      if (!cut) return undefined;
      const p = flowRectToPage(page, mapRect(cut, m));
      return { x: p.x + dx, y: p.y, width: p.width, height: p.height };
    };
    const place = (list: readonly Ink[]): Ink[] => list.flatMap((ink) => {
      const box = onSheet(ink.box);
      if (!box) return [];
      const shape = ink.shape?.flatMap((r) => onSheet(r) ?? []);
      return [{ ...ink, box, ...(shape ? { shape } : {}) }];
    });
    const shapes: PictureShapes = pageIsVertical(page) ? false : { mirrored: pageIsMirrored(page) };
    const text = place(frameInk(blocks, false).filter((i) => i.kind === 'text'));
    // The decoration is painted before the frames of layer 0 and up
    // (`composedPaintOrder`): their fills and pictures hide it.
    const opaque = f.layer >= 0 ? place(frameInk(blocks, true, shapes).filter((i) => i.kind !== 'text')) : [];
    for (const [id, el] of elements) {
      const covers = el.over ? text : [...text, ...opaque];
      if (covers.length === 0) continue;
      let area = 0;
      const decoWords: string[] = [];
      const frameWords: string[] = [];
      const seen = new Set<Ink>();
      for (const ink of el.ink) {
        const cuts = inkCuts(ink, covers, depth);
        if (cuts.length === 0) continue;
        area += unionArea(cuts.map((x) => x.cut));
        if (ink.text !== undefined) decoWords.push(ink.text);
        for (const { c } of cuts) {
          if (seen.has(c)) continue;
          seen.add(c);
          if (c.kind === 'text' && c.text !== undefined) frameWords.push(c.text);
        }
      }
      const overlapMm2 = r1(area / (mmPx * mmPx));
      if (overlapMm2 < MIN_AREA_MM2) continue;
      const words = first40(frameWords);
      warnings.push({
        kind: 'decorationOverlap',
        template: input.template.id,
        frame: f.name,
        configPath: f.configPath,
        element: id,
        ...(el.path !== undefined ? { elementPath: el.path } : {}),
        decorationText: first40(decoWords),
        ...(words ? { text: words } : {}),
        overlapMm2,
        fenceIndex: input.fenceIndex,
        ...(input.locale ? { locale: input.locale } : {}),
        ...(f.sourceStart !== undefined ? { sourceStart: f.sourceStart, sourceEnd: f.sourceEnd } : {}),
        pageIndex: page.index,
      });
    }
  }
  return warnings;
}
