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
