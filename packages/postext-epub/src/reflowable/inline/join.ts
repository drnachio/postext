// The lines of a paragraph joined into running text again.

import type { VDTLine, VDTLineSegment } from 'postext';
import type { InlineItem } from '../model.js';
import type { InlineContext } from './context.js';
import { QUESTION, NO_AKI_BEFORE } from './cjk.js';
import { joinRuby } from './ruby.js';
import { lineItems } from './lineItems.js';

/** Characters set without spaces between words: a line may break right
 *  before or after one with nothing between them. */
const UNSPACED = /[⺀-⿿　-〿぀-ヿ㄀-ㇿ㈀-鿿豈-﫿︰-﹏＀-￯฀-໿က-႟ក-៿\u{20000}-\u{3FFFF}]/u;

const HYPHENS = /[-‐]$/;

/** Text runs flowing into one paragraph (or heading, list item, cell…). */
export interface TextSink {
  inl: InlineItem[];
  /** The last line appended, which decides how the next one joins. */
  prev?: VDTLine;
}

function lastText(inl: InlineItem[]): Extract<InlineItem, { t: 'text' }> | undefined {
  for (let i = inl.length - 1; i >= 0; i--) {
    const item = inl[i]!;
    if (item.t === 'text') return item;
    if (item.t === 'raw') return undefined;
  }
  return undefined;
}

const firstCp = (s: string): string => (s.charCodeAt(0) >= 0xd800 && s.charCodeAt(0) <= 0xdbff && s.length > 1 && s.charCodeAt(1) >= 0xdc00 && s.charCodeAt(1) <= 0xdfff ? s.slice(0, 2) : s[0]!);

const lastCp = (s: string): string => (s.length === 0 ? '' : s.charCodeAt(s.length - 1) >= 0xdc00 && s.charCodeAt(s.length - 1) <= 0xdfff && s.length > 1 && s.charCodeAt(s.length - 2) >= 0xd800 && s.charCodeAt(s.length - 2) <= 0xdbff ? s.slice(-2) : s[s.length - 1]!);

function lastChar(inl: InlineItem[]): string {
  for (let i = inl.length - 1; i >= 0; i--) {
    const item = inl[i]!;
    if (item.t === 'text' && item.text.length > 0) return lastCp(item.text);
    if (item.t === 'raw') {
      if (item.xhtml === '<br/>' || item.xhtml.startsWith('<ruby') || item.xhtml.startsWith('<span class="pt-kunten"')) return '';
      return 'x';
    }
  }
  return '';
}

function firstChar(items: InlineItem[]): string {
  for (const item of items) {
    if (item.t === 'text' && item.text.length > 0) return firstCp(item.text);
    if (item.t === 'raw') return 'x';
  }
  return '';
}

/** Append a line to `sink`, joined to the line before it (or after a line
 *  break, `hardBreak`: a line the author ended). `before` (page starts,
 *  anchors) goes right before the line's text. */
export function appendLine(sink: TextSink, line: VDTLine, ctx: InlineContext, before: InlineItem[] = [], segments?: VDTLineSegment[], hardBreak = false): void {
  const items = lineItems(line, ctx, segments);
  const prev = sink.prev;
  // A line after a forced break inside a paragraph (#620) opens a line of
  // its own in the reflowed text too, across a column or page break.
  if ((hardBreak || prev?.hardBreak) && sink.inl.length > 0) {
    sink.inl.push({ t: 'raw', xhtml: '<br/>' });
  } else if (prev && sink.inl.length > 0) {
    const last = lastText(sink.inl);
    const tail = last ? lastCp(last.text) : lastChar(sink.inl);
    if (prev.hyphenated) {
      // The break added the hyphen the line ends on, unless the text has
      // it (a compound) or the line ends at a dash or inside a URL.
      if (!prev.hardHyphen && last && HYPHENS.test(last.text)) {
        last.text = last.text.slice(0, -1);
        // Catalan: `il-` | `lusió` was `il·lusió` (the hyphen took the
        // middle dot's place).
        if (/^ca\b/i.test(ctx.lang) && /[lL]$/.test(last.text) && /^[lL]/.test(firstChar(items))) last.text += '·';
      }
    } else if (tail && !/\s/.test(tail) && !HYPHENS.test(tail)) {
      const next = firstChar(items);
      const brokeAtSpace = prev.plainEnd !== undefined && line.plainStart !== undefined && line.plainStart > prev.plainEnd;
      if (next && !/\s/.test(next) && ((!UNSPACED.test(tail) && !UNSPACED.test(next)) || brokeAtSpace)) {
        sink.inl.push({ t: 'text', text: ' ', fmt: {} });
      } else if (next && ctx.spaceAfterQuestion && QUESTION.test(tail) && !NO_AKI_BEFORE.test(next)) {
        // A ？ or ！ that ended a printed line, where its space went (#418).
        sink.inl.push({ t: 'text', text: '\u3000', fmt: {} });
      }
    }
  }
  // A jukugo word the line break cut goes on in the same `<ruby>`.
  const last = sink.inl[sink.inl.length - 1];
  if (before.length === 0 && last?.t === 'raw' && items[0]?.t === 'raw' && joinRuby(last, items[0])) items.shift();
  sink.inl.push(...before, ...items);
  sink.prev = line;
}

/** Append every line of a block (or of a fragment of one). A line marked
 *  the paragraph's last with more lines after it in the same fragment
 *  ended at a line break the author typed. Empty lines padded under a QR
 *  link note to match the code's print height are dropped (#2268). */
export function appendLines(sink: TextSink, lines: readonly VDTLine[], ctx: InlineContext, beforeLine?: (line: VDTLine, i: number) => InlineItem[]): void {
  const src = lines[0]?.qr ? lines.filter((l, i) => i === 0 || (l.segments?.length ?? 0) > 0 || l.text.length > 0) : lines;
  src.forEach((line, i) => appendLine(sink, line, ctx, beforeLine?.(line, i) ?? [], undefined, i > 0 && src[i - 1]!.isLastLine === true));
}
