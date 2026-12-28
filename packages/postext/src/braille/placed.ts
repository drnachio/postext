// The figures and the tables that the print places from a `:ref` (#2802).
// The print sets such a resource in the first free place after the text
// that cites it. Braille has no such places: the resource is written once,
// after the block with its first printed reference. A resource with a
// `::resource` anywhere in the book stays there, at the first one.

import type { ContentBlock } from '../parse/types.js';
import { resolveDesignSlot } from '../defaults/structure/headerFooter/resolve.js';
import { pickExerciseStyle, solutionsOf } from '../defaults/boxes/exercises.js';
import { resolvePageTemplate } from '../composed/templates/resolve.js';
import { exerciseSettingsFor } from '../exercises/build.js';
import { isOverlayExercise } from '../exercises/overlay.js';
import { resolveResourcePlacement } from '../pipeline/floats/floatPlacement.js';
import { BIBLIOGRAPHY_STYLE_ID } from '../pipeline/references/citations.js';
import { resourceRefId } from '../pipeline/references/crossRefs.js';
import { numberTitlesFor } from '../pipeline/sections/headingStyles.js';
import type { ResolvedDesignElement, Resource, ResourceType } from '../types.js';
import type { ResolvedConfig } from '../vdt.js';
import { designImageId } from '../word/semantic/design/pictures.js';
import { headingLevelOf } from '../word/semantic/design/values.js';
import type { BrailleWarning } from './types.js';

/** The blocks that write something of their own. */
const WRITES: ReadonlySet<ContentBlock['type']> = new Set(['paragraph', 'listItem', 'blockquote', 'mathDisplay', 'code', 'resourceBlock', 'score']);

const opens = (b: ContentBlock, name: string): boolean => b.type === 'containerStart' && b.containerName === name;
const directive = (b: ContentBlock, ...names: string[]): boolean => b.type === 'directive' && names.includes(b.directiveName ?? '');

/** The index of the block that closes the container opened at `i`. */
function endOf(blocks: readonly ContentBlock[], i: number): number {
  const id = blocks[i]!.containerId;
  const end = blocks.findIndex((b, k) => k > i && b.type === 'containerEnd' && b.containerId === id);
  return end < 0 ? blocks.length - 1 : end;
}

/** The blocks whose references the print sets: not those of a hint, of an
 *  exercise laid over a page, or of a solution that is printed nowhere. */
function printedBlocks(blocks: readonly ContentBlock[], resolved: ResolvedConfig): number[] {
  const settings = exerciseSettingsFor(resolved);
  const solutions = blocks.flatMap((b, i) => (directive(b, 'solutions') ? [{ i, book: b.directiveAttrs?.scope === 'book' }] : []));
  // With neither an exercise nor a list of solutions, the words of a
  // solution are text like any other.
  const plain = solutions.length === 0 && !blocks.some((b) => opens(b, 'exercise'));
  const out: number[] = [];
  let exercise: { end: number; placement: string } | undefined;
  for (let i = 0; i < blocks.length; i++) {
    const b = blocks[i]!;
    if (exercise && i > exercise.end) exercise = undefined;
    if (opens(b, 'exercise')) {
      const end = endOf(blocks, i);
      if (isOverlayExercise(b.containerAttrs)) {
        i = end;
        continue;
      }
      const { placement } = solutionsOf(pickExerciseStyle(settings.styles, b.containerAttrs?.style), settings.exercises);
      exercise = { end, placement };
    } else if (!plain && (opens(b, 'hint') || opens(b, 'solution'))) {
      const placement = exercise && opens(b, 'solution') ? exercise.placement : 'none';
      const listed = placement === 'directive' && solutions.some((s) => s.i > i && !s.book);
      if (placement === 'none' || (placement === 'directive' && !listed)) i = endOf(blocks, i);
      continue;
    }
    if (b.footnoteDef === undefined) out.push(i);
  }
  return out;
}

/** The block after which a resource cited in block `i` is written: the end
 *  of the box or of the list it is in, the text that a heading opens, or
 *  the paragraph that goes on after a formula. `boxes` has the end of the
 *  outermost box of each block. */
function anchorAfter(blocks: readonly ContentBlock[], i: number, boxes: ReadonlyMap<number, number>): number {
  const next = (k: number): number => {
    do k++; while (blocks[k]?.footnoteDef !== undefined);
    return k;
  };
  let at = i;
  for (;;) {
    const box = boxes.get(at);
    if (box !== undefined) return box;
    let k = next(at);
    if (blocks[at]!.type === 'heading') {
      while (blocks[k] && blocks[k]!.type !== 'heading' && !WRITES.has(blocks[k]!.type) && !boxes.has(k)) {
        const b = blocks[k]!;
        if (b.type === 'containerEnd' || directive(b, 'references', 'bibliography') || b.containerAttrs?.style === BIBLIOGRAPHY_STYLE_ID) return at;
        k = next(k);
      }
      if (!blocks[k]) return at;
      at = k;
    } else if (blocks[at]!.type === 'listItem' && blocks[k]?.type === 'listItem') {
      at = k;
    } else if (blocks[k]?.type === 'mathDisplay' && blocks[next(k)]?.continuesParagraph) {
      at = next(k);
    } else {
      return at;
    }
  }
}

/** The end of the outermost box that each block stands in, its opening
 *  included. */
function boxEnds(blocks: readonly ContentBlock[]): Map<number, number> {
  const out = new Map<number, number>();
  for (let i = 0; i < blocks.length; i++) {
    if (!opens(blocks[i]!, 'callout')) continue;
    for (const end = endOf(blocks, i); i <= end; i++) out.set(i, end);
    i--;
  }
  return out;
}

/** What the print places in another way than block by block. */
export interface PlacedResources {
  /** The resources to write after a block, the end of a box or the text of
   *  a note, in the order they are cited. */
  after: Map<ContentBlock, string[]>;
  /** Each `::resource` of a figure that floats and is already placed. It is
   *  one more reference to it. */
  repeated: Set<ContentBlock>;
}

/** The later `::resource`s of the resources that the print sets once: those
 *  that float, and those set after the paragraph that cites them first. The
 *  frames of a composed page set every one, and an image of Markdown stands
 *  where it is written. */
function repeatedBlocks(chapters: readonly { blocks: ContentBlock[] }[], positionOf: (id: string) => string | undefined, isResource: (id: string) => boolean): Set<ContentBlock> {
  const out = new Set<ContentBlock>();
  const cited = new Set<string>();
  const set = new Set<string>();
  for (const { blocks } of chapters) {
    let page = -1;
    for (const [i, b] of blocks.entries()) {
      if (opens(b, 'composedPage')) page = endOf(blocks, i);
      if (b.type === 'resourceBlock' && b.resourceId) {
        const id = b.resourceId;
        const position = positionOf(id);
        const once = position !== undefined && position !== 'here' && (position !== 'paragraph' || cited.has(id));
        if (once && !b.gfm && set.has(id) && i > page) out.add(b);
        set.add(id);
      } else if (b.footnoteDef === undefined) {
        for (const { ref } of b.spans) {
          const id = ref && !ref.anchor ? resourceRefId(ref.resourceId, isResource) : '';
          if (id && !set.has(id)) cited.add(id);
        }
      }
    }
  }
  return out;
}

/** What the print places from a reference, and what it does not repeat. */
export function placedResources(
  chapters: readonly { blocks: ContentBlock[] }[],
  resolved: ResolvedConfig,
  resources: ReadonlyMap<string, Resource>,
  types: readonly ResourceType[],
): PlacedResources {
  const done = new Set<string>();
  for (const { blocks } of chapters) for (const b of blocks) if (b.type === 'resourceBlock' && b.resourceId) done.add(b.resourceId);
  const typeById = new Map(types.map((t) => [t.id, t]));
  const isResource = (id: string): boolean => resources.has(id);
  const positionOf = (id: string): string | undefined => {
    const r = resources.get(id);
    return r && resolveResourcePlacement(r, typeById.get(r.typeId)).position;
  };
  const after = new Map<ContentBlock, string[]>();
  const place = (cited: ContentBlock, anchor: () => ContentBlock, note = false): void => {
    for (const { ref } of cited.spans) {
      if (!ref || ref.anchor) continue;
      const id = resourceRefId(ref.resourceId, isResource);
      const position = done.has(id) ? undefined : positionOf(id);
      if (!position || position === 'here' || (note && position === 'paragraph')) continue;
      done.add(id);
      const at = anchor();
      after.set(at, [...(after.get(at) ?? []), id]);
    }
  };
  for (const { blocks } of chapters) {
    const boxes = boxEnds(blocks);
    // A title that its number stands for is not printed.
    const titled = numberTitlesFor(blocks, resolved);
    const called = new Set<string>();
    for (const i of printedBlocks(blocks, resolved)) {
      place(titled[i]!, () => blocks[anchorAfter(blocks, i, boxes)]!);
      for (const s of titled[i]!.spans) if (s.footnote) called.add(s.footnote.id);
    }
    // The notes after the chapter are text of the page. No place follows
    // one at the foot of a column.
    if (resolved.footnotes.placement !== 'chapterEnd') continue;
    for (const id of called) {
      const def = blocks.find((b) => b.footnoteDef === id);
      if (!def) continue;
      place(def, () => def, true);
      for (const s of def.spans) if (s.footnote) called.add(s.footnote.id);
    }
  }
  return { after, repeated: repeatedBlocks(chapters, positionOf, isResource) };
}

/** The design that the print draws at a block: that of a heading, of the
 *  page of a part, or of a composed page. */
function designOf(b: ContentBlock, resolved: ResolvedConfig): readonly ResolvedDesignElement[] {
  if (b.type === 'heading') {
    const design = headingLevelOf(resolved, b)?.advancedDesign;
    return design?.enabled ? design.slot.elements : [];
  }
  if (b.containerName === 'part') return resolved.parts.design.elements;
  const id = b.containerName === 'composedPage' ? b.composedPage?.template ?? b.containerAttrs?.template : undefined;
  const template = id && resolvePageTemplate({ pageTemplates: resolved.pageTemplates, calloutStyles: resolved.calloutStyles }, id);
  return template ? resolveDesignSlot(template.decoration, 'header').elements : [];
}

/** Say what a design prints and the walk of the blocks does not meet: the
 *  title and the label of a frame, the described pictures of a design, and
 *  the words that a composed page takes from its fence. */
export function warnDesign(b: ContentBlock, resolved: ResolvedConfig, resources: ReadonlyMap<string, Resource>, warn: (code: BrailleWarning['code'], message: string) => void): void {
  const attrs = b.type === 'heading' ? b.attrs : b.containerAttrs;
  if (b.containerName === 'frame' && (attrs?.title?.trim() || attrs?.label?.trim())) {
    warn('skipped', 'The title and the label of a `:::frame` are left out of the braille edition');
  }
  const elements = designOf(b, resolved);
  if (elements.some((el) => el.kind === 'image' && !el.decorative && resources.get(designImageId(el.resourceId, attrs) ?? '')?.altText?.trim())) {
    warn('skipped', 'The pictures of the design of a page are left out of the braille edition');
  }
  const words = (content = ''): boolean => [...content.matchAll(/\{attr\.([\w-]+)\}/g)].some((m) => attrs?.[m[1]!]?.trim());
  if (b.containerName === 'composedPage' && elements.some((el) => el.kind === 'text' && words(el.content))) {
    warn('skipped', 'The words that a composed page takes from its attributes are left out of the braille edition');
  }
}
