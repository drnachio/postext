// The dash that opens a line of dialogue in a language that ties its words
// (Cyrillic #1747, Polish, Czech… #1965): its space keeps its own width on
// a justified line, so the dashes of a conversation and the words after
// them stand in one column. The space becomes a no-break one, so no line
// ends on the dash either; one character for one, so spans and source map
// hold.
import type { ContentBlock, InlineSpan } from '../../parse/types.js';
import type { ResolvedBodyTextConfig } from '../../types.js';

const NBSP = String.fromCharCode(0xa0);
const OPENING_DASH = /^[—–] (?=\S)/;

function withFixedSpace(block: ContentBlock): ContentBlock {
  if ((block.type !== 'paragraph' && block.type !== 'blockquote') || block.rawBody !== undefined || !OPENING_DASH.test(block.text)) return block;
  // The space may open the second span (a dash, then bold words).
  let at = 0;
  const spans: InlineSpan[] = block.spans.map((s) => {
    const k = 1 - at;
    at += s.text.length;
    return k >= 0 && k < s.text.length && s.text[k] === ' ' && !s.math && !s.mathRender
      ? { ...s, text: s.text.slice(0, k) + NBSP + s.text.slice(k + 1) }
      : s;
  });
  if (spans.map((s) => s.text).join('') !== block.text.slice(0, 1) + NBSP + block.text.slice(2)) return block;
  return { ...block, spans, text: block.text.slice(0, 1) + NBSP + block.text.slice(2) };
}

const memo = new WeakMap<ContentBlock[], ContentBlock[]>();

/** The blocks with the space of their opening dashes fixed, under
 *  `bodyText.wordTies: 'avoid'` in such a document; `blocks` itself
 *  otherwise, or when none opens on a dash. Memoised on the parsed array. */
export function dialogueDashFor(blocks: ContentBlock[], body: Pick<ResolvedBodyTextConfig, 'wordTies' | 'wordTieLanguage'>): ContentBlock[] {
  if (body.wordTies !== 'avoid' || body.wordTieLanguage === undefined) return blocks;
  let out = memo.get(blocks);
  if (!out) {
    let changed = false;
    const next = blocks.map((b) => {
      const d = withFixedSpace(b);
      if (d !== b) changed = true;
      return d;
    });
    out = changed ? next : blocks;
    memo.set(blocks, out);
  }
  return out;
}
