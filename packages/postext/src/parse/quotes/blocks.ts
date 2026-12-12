// The quotes of a parsed text's blocks (#1965): set once the blocks and
// their source maps are read, so a character set inside a pair maps to the
// mark it stands beside.
import type { ContentBlock, DesignSource } from '../types.js';
import type { ResolvedQuotePairs } from '../../types/text/typography.js';
import { remapThrough, smartQuoteSpans, smartQuoteText } from './text.js';

/** Blocks of running text: the others hold no prose (code, scores,
 *  formulas) or none of their own. */
const TEXT_BLOCKS = new Set<ContentBlock['type']>(['heading', 'paragraph', 'blockquote', 'listItem']);

/** Whether the character at source offset `at` is inside one of `ranges`
 *  (the block's inline code). */
function inRanges(ranges: ReadonlyArray<{ start: number; end: number }> | undefined, at: number | undefined): boolean {
  return ranges !== undefined && at !== undefined && ranges.some((r) => at >= r.start && at < r.end);
}

/** The block's text, spans and source map with their quotes set (and its
 *  forced title breaks moved with them); the block itself when nothing
 *  changes. */
function quotedBlock(block: ContentBlock, pairs: ResolvedQuotePairs): ContentBlock {
  if (!TEXT_BLOCKS.has(block.type) || block.rawBody !== undefined) return block;
  const code = block.inlineCode;
  const skip = (map: readonly number[]) => (i: number): boolean => inRanges(code, map[i]);
  const set = smartQuoteSpans(block.spans, pairs, skip(block.sourceMap), block.lang);
  let out = block;
  if (set) {
    const text = set.spans.map((s) => s.text).join('');
    const firstAt: number[] = [];
    if (block.titleBreaks) for (let j = set.from.length - 1; j >= 0; j--) firstAt[set.from[j]!] = j;
    out = {
      ...block,
      text,
      spans: set.spans,
      sourceMap: remapThrough(block.sourceMap, set.from),
      ...(block.titleBreaks ? { titleBreaks: block.titleBreaks.map((k) => firstAt[k] ?? k) } : {}),
    };
  }
  if (block.literalBreaks) {
    const lit = smartQuoteSpans(block.literalBreaks.spans, pairs, skip(block.literalBreaks.sourceMap), block.lang);
    if (lit) {
      out = out === block ? { ...block } : out;
      out.literalBreaks = { text: lit.spans.map((s) => s.text).join(''), spans: lit.spans, sourceMap: remapThrough(block.literalBreaks.sourceMap, lit.from) };
    }
  }
  return out;
}

/** A design's text with its quotes set, in the language of the box it
 *  prints in when that names one. */
function quotedSource(source: DesignSource, pairs: ResolvedQuotePairs, lang: string | undefined): DesignSource {
  const edit = smartQuoteText(source.text, pairs, (i) => source.prefix !== undefined && i < source.prefix, lang !== undefined ? { langAt: () => lang } : undefined);
  return edit ? { ...source, text: edit.text, sourceMap: remapThrough(source.sourceMap, edit.from) } : source;
}

/**
 * `result` with the straight quotes of its blocks set as `pairs`
 * (`typography.quotes`, #1965): paragraphs, headings, quotations and list
 * items, and the texts a box's design prints from the document. Their
 * inline code is left alone. Under `'auto'` a block or a run that names
 * its language takes that language's pairs (#2012). `result` itself
 * without pairs; its blocks are replaced in place otherwise (the parse
 * made them).
 */
export function smartQuoteBlocks<T extends { blocks: ContentBlock[] }>(result: T, pairs: ResolvedQuotePairs | undefined): T {
  if (!pairs) return result;
  for (let i = 0; i < result.blocks.length; i++) {
    const block = result.blocks[i]!;
    let next = quotedBlock(block, pairs);
    if (block.designSources) {
      const sources: Record<string, DesignSource> = {};
      for (const [id, source] of Object.entries(block.designSources)) sources[id] = quotedSource(source, pairs, block.lang);
      next = { ...next, designSources: sources };
    }
    if (next !== block) result.blocks[i] = next;
  }
  return result;
}

/** `pairs` as part of a parse memo's key: `''` for none. */
export function quotePairsKey(pairs: ResolvedQuotePairs | undefined): string {
  return pairs ? `q${pairs.primary.join('')}${pairs.secondary.join('')}${pairs.spaceInside[0]}${pairs.language ?? ''}` : '';
}
