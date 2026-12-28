// The number and the title of a `:::part` (#2803), as the page of the part
// shows them. The page is drawn by `parts.design`, from the attributes of
// the fence, so the walk of the blocks does not meet them.

import { resolveDesignText, type DesignPlaceholderContext } from '../design/placeholders.js';
import type { ContentBlock } from '../parse/types.js';
import { TITLE_BREAK_RE } from '../parse/inlineFormatting.js';
import { parsePartNumber, partHasPage, partPageAttr } from '../pipeline/sections/parts.js';
import type { ResolvedConfig, VDTPage } from '../vdt.js';
import { printed } from '../word/semantic/design/pictures.js';

/** Words of the page of a part, and whether they can hold inline marks. */
export interface PartWords {
  text: string;
  marked: boolean;
}

/** What a design text names of its part. */
const PART_FIELD_RE = /\{(titleText|partTitle|number\w*|partNumber)\}/g;

/** Whether the print gives the part `b` a page of its own. */
export function partIsDrawn(b: ContentBlock, resolved: ResolvedConfig): boolean {
  return partHasPage({ page: partPageAttr(b.containerAttrs?.page) }, resolved.parts.page);
}

/**
 * The words with the number or the title of the part `b`, in the order of
 * its design. Without a design the number and the title stand together, as
 * the default opener sets them.
 */
export function partWords(b: ContentBlock, resolved: ResolvedConfig, metadata: Record<string, unknown>): PartWords[] {
  const number = (b.containerAttrs?.number ?? '').trim();
  const title = (b.containerAttrs?.title ?? '').trim().replace(TITLE_BREAK_RE, ' ');
  const { elements } = resolved.parts.design;
  if (elements.length === 0) {
    const levels = resolved.headings.levels;
    const separator = (levels.find((l) => l.level === 1) ?? levels[0])?.numberSeparator ?? ' ';
    const text = (number ? number + separator + title : title).trim();
    return text ? [{ text, marked: false }] : [];
  }
  const numeric = parsePartNumber(number);
  const placeholders: DesignPlaceholderContext = {
    kind: 'part',
    page: { index: 0, pageLabel: '' } as unknown as VDTPage,
    allPages: [],
    metadata,
    chapterTitleByPageIndex: [''],
    chapterNumberByPageIndex: [''],
    partTitleByPageIndex: [title],
    partNumberByPageIndex: [number],
    numerals: resolved.numerals,
    heading: {
      titleText: title,
      formattedNumber: number,
      ...(numeric !== undefined ? { numericValue: numeric } : {}),
      locale: resolved.locale,
      chapterNumber: '',
      attrs: b.containerAttrs,
    },
  };
  return printed(elements).flatMap((el) => {
    if (el.kind !== 'text') return [];
    const content = el.content ?? '';
    const shows = [...content.matchAll(PART_FIELD_RE)].some((m) => resolveDesignText(m[0], placeholders).trim());
    const text = shows ? resolveDesignText(content, placeholders).replace(/\s+/g, ' ').trim() : '';
    return text ? [{ text, marked: !!el.inlineMarks }] : [];
  });
}
