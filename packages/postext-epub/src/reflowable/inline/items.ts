// Work on a paragraph's inline items: its initial, its plain text, the
// spaces inside its links and formats.

import type { VDTDropCap } from 'postext';
import type { InlineItem } from '../model.js';
import { formatKey, EMPTY_FORMAT_KEY } from './format.js';
import { authoredLink, linkKey } from './links.js';

/** Return the detached letter to the paragraph at its logical offset.
 *  Page markers and anchors take no space. An opening quote left on
 *  the body line keeps its own formatting before the styled letter. */
export function insertInitial(items: InlineItem[], cap: VDTDropCap, xhtml: string): void {
  let left = cap.plainStart;
  let i = 0;
  for (; i < items.length; i++) {
    const item = items[i]!;
    if (item.t === 'page' || item.t === 'anchor') continue;
    if (left === 0 || item.t !== 'text') break;
    if (item.text.length > left) {
      items.splice(i, 1, { ...item, text: item.text.slice(0, left) }, { ...item, text: item.text.slice(left) });
      i++;
      break;
    }
    left -= item.text.length;
  }
  const span: InlineItem = { t: 'raw', xhtml, ...(cap.href ? { link: authoredLink(cap.href) } : {}) };
  items.splice(i, 0, span);
  if (cap.spaceAfter) items.splice(i + 1, 0, { t: 'text', text: cap.spaceAfter, fmt: {} });
}

/** The plain text of inline items (labels, titles, alt text). */
export function plainText(inl: readonly InlineItem[]): string {
  return inl.map((i) => (i.t === 'text' ? i.text : '')).join('').replace(/\s+/g, ' ').trim();
}

/** A space with no link of its own between two runs that share one takes
 *  it, so linked words separated by spaces stay one link. */
export function bridgeLinks(inl: InlineItem[]): InlineItem[] {
  for (let i = 1; i < inl.length - 1; i++) {
    const item = inl[i]!;
    if (item.t !== 'text' || item.link || /\S/.test(item.text)) continue;
    const a = inl[i - 1]!;
    const b = inl[i + 1]!;
    if ((a.t === 'text' || a.t === 'raw') && (b.t === 'text' || b.t === 'raw') && a.link && b.link && linkKey(a.link) === linkKey(b.link)) {
      inl[i] = { ...item, link: a.link };
    }
  }
  // Likewise a plain space between two runs in one format (two bold words)
  // takes their format, so they make one element.
  for (let i = 1; i < inl.length - 1; i++) {
    const item = inl[i]!;
    if (item.t !== 'text' || /\S/.test(item.text)) continue;
    const fk = formatKey(item.fmt);
    const a = inl[i - 1]!, b = inl[i + 1]!;
    if (fk !== EMPTY_FORMAT_KEY && (!item.fmt.mark || fk !== formatKey({ mark: item.fmt.mark }))) continue;
    if (a.t === 'text' && b.t === 'text' && linkKey(a.link) === linkKey(b.link) && linkKey(item.link) === linkKey(a.link) && formatKey(a.fmt) === formatKey(b.fmt)) {
      inl[i] = { ...item, fmt: a.fmt };
    }
  }
  return inl;
}
