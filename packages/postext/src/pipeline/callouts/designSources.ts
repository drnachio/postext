/**
 * The words of the document a drawn box prints (#1812).
 *
 * An exercise draws some of its text with a design: the two columns of
 * pairs to join. The expansion records where each character of those
 * texts is written (`ContentBlock.designSources`, on the box's opening
 * marker); once the box is laid out its design's text blocks take them,
 * as a title a design paints takes its heading's, so a click, a caret and
 * a selection stand among their characters. An empty text of the
 * editing layout takes the place its words are typed at (#1863).
 */
import type { ContentBlock } from '../../parse/index.js';
import type { VDTBlock } from '../../vdt.js';

/** Give the design texts of `frame` the places in the source the opening
 *  marker `open` of its box records for them, moved by `bodyOffset`. */
export function stampDesignSources(frame: VDTBlock, open: ContentBlock | undefined, bodyOffset: number): void {
  stampBoxTitle(frame, open, bodyOffset);
  const sources = open?.designSources;
  if (!sources || !frame.designOverlay) return;
  for (const block of frame.designOverlay.blocks) {
    if (block.kind !== 'text' || block.elementId === undefined) continue;
    const source = sources[block.elementId];
    // An empty text: the place its words are typed at (#1863), a caret
    // and no character.
    if (source?.place !== undefined && source.text === '') {
      block.sourceStart = block.sourceEnd = source.place + bodyOffset;
      block.sourceText = '';
      block.sourceMap = [];
      continue;
    }
    const prefix = source?.prefix ?? 0;
    if (!source || source.sourceMap.length <= prefix || source.sourceMap.length !== source.text.length) continue;
    const map = source.sourceMap.map((o) => o + bodyOffset);
    block.sourceStart = map[prefix]!;
    block.sourceEnd = source.sourceEnd !== undefined ? source.sourceEnd + bodyOffset : map[map.length - 1]! + 1;
    block.sourceText = source.text;
    block.sourceMap = map;
    if (prefix > 0) block.sourcePrefixLen = prefix;
  }
}

/** Give the title a box prints from its fence (`title="…"`, the text the
 *  layout marks `attr: 'title'`) the place of the attribute's value
 *  (#1888), as a part opener's title has: its range, and a map of its
 *  characters when it is printed as written (a letter for a letter, its
 *  capitals included). An escape in the value leaves the range alone. */
function stampBoxTitle(frame: VDTBlock, open: ContentBlock | undefined, bodyOffset: number): void {
  const at = open?.containerAttrSources?.title;
  const value = open?.containerAttrs?.title;
  if (!at || value === undefined || !frame.designOverlay) return;
  const title = frame.designOverlay.blocks.find((b) => b.kind === 'text' && b.attr === 'title' && b.elementId === undefined);
  if (!title || title.kind !== 'text') return;
  const start = at.sourceStart + bodyOffset;
  const end = at.sourceEnd + bodyOffset;
  title.sourceStart = start;
  title.sourceEnd = end;
  if (end - start === value.length && title.sourceText?.length === value.length) {
    title.sourceMap = Array.from({ length: value.length }, (_, i) => start + i);
  } else {
    delete title.sourceMap;
  }
}
