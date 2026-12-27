// Whitespace of a block's spans collapsed as pretext collapses it. Split out
// of sourceMapping.ts.
import type { InlineSpan } from '../types.js';
import { TAB_PLACEHOLDER } from '../inlineFormatting.js';
import { sliceSpan } from '../links.js';

/** Whether a character code is whitespace that pretext's
 *  `normalizeWhitespaceNormal` collapses: space, tab, line feed, form
 *  feed, carriage return. */
export const collapsible = (c: number): boolean => c === 0x20 || (c >= 0x09 && c <= 0x0d && c !== 0x0b);

/**
 * Collapse runs of `[ \t\n\r\f]` to a single space and strip leading/trailing
 * whitespace across spans. Mirrors pretext's `normalizeWhitespaceNormal` so
 * that `spans` and the block's plain text stay aligned with what the layout
 * engine actually renders — otherwise cursor/selection mapping drifts by one
 * character per collapsed whitespace character.
 */
export function normalizeWhitespaceInSpans(spans: InlineSpan[], keep = false): InlineSpan[] {
  const out: InlineSpan[] = [];
  let inSpace = true; // start true to strip leading whitespace
  // `keep` (the editing layout, #1788): every space of the text stays,
  // the ones in a row, the ones that end it and the ones it opens with
  // (#1805: the callers take a line's indentation off before it is read).
  // After a tab the spaces go.
  let lead = !keep;
  for (const span of spans) {
    // A tab (#622) takes the spaces around it: the one collapsed before it
    // is dropped, and the ones after it are not kept.
    if (span.tab && span.text === TAB_PLACEHOLDER) {
      dropTrailingSpace(out);
      out.push({ ...span, text: '\t' });
      inSpace = true;
      lead = true;
      continue;
    }
    // `kept[i]`: characters kept before `span.text[i]` — remaps link ranges.
    const kept: number[] | undefined = span.links ? [] : undefined;
    // The text is copied run by run: a span with nothing to collapse
    // keeps its own string.
    const source = span.text;
    let text = '';
    let from = 0;
    let length = 0;
    for (let i = 0; i < source.length; i++) {
      const c = source.charCodeAt(i);
      kept?.push(length);
      if (!collapsible(c)) {
        length++;
        inSpace = false;
        lead = false;
      } else if (keep && c === 0x20 && !lead) {
        length++;
        inSpace = true;
      } else if (inSpace) {
        text += source.slice(from, i);
        from = i + 1;
      } else {
        if (c !== 0x20) {
          text += `${source.slice(from, i)} `;
          from = i + 1;
        }
        length++;
        inSpace = true;
      }
    }
    text = from === 0 ? source : text + source.slice(from);
    if (!kept) {
      out.push({ ...span, text });
      continue;
    }
    kept.push(text.length);
    const { links, ...rest } = span;
    const moved = (links ?? [])
      .map((l) => ({ ...l, start: kept[l.start]!, end: kept[l.end]! }))
      .filter((l) => l.end > l.start);
    out.push(moved.length > 0 ? { ...rest, text, links: moved } : { ...rest, text });
  }
  // Strip trailing space from the last span that contributed content
  for (let i = keep ? -1 : out.length - 1; i >= 0; i--) {
    const text = out[i]!.text;
    if (text.length === 0) continue;
    if (text.endsWith(' ')) {
      out[i] = sliceSpan(out[i]!, 0, text.length - 1);
    }
    break;
  }
  return out.filter((s) => s.text.length > 0);
}

/** Drop the space the spans so far end on (collapsed whitespace before a
 *  tab, #622), if any. */
function dropTrailingSpace(out: InlineSpan[]): void {
  for (let i = out.length - 1; i >= 0; i--) {
    const text = out[i]!.text;
    if (text.length === 0) continue;
    if (text.endsWith(' ') && !out[i]!.tab) out[i] = sliceSpan(out[i]!, 0, text.length - 1);
    return;
  }
}
