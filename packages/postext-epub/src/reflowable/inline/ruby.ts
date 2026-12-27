// Ruby bases and their readings.

import type { VDTLineSegment, VDTRuby } from 'postext';
import type { InlineItem } from '../model.js';
import { xmlText } from './text.js';
import type { InlineContext } from './context.js';
import { formatOf, wrapFormat } from './format.js';
import { linkKey } from './links.js';

/** A ruby base and its reading, inside a `<ruby>`. */
function rubyPair(seg: VDTLineSegment, ctx: InlineContext): string {
  return `${wrapFormat(xmlText(seg.text), formatOf(seg, seg, { ...ctx, lang: '' }))}<rt>${xmlText(seg.ruby!.text)}</rt>`;
}

/** The annotation a ruby base belongs to, when the layout names it
 *  (`VDTRuby.id`, #422): the bases of one jukugo reading share it and go
 *  in one `<ruby>`, their readings alternating with them, so a reading
 *  system can let a reading run over its neighbour base. Without it,
 *  every base is a `<ruby>` of its own. */
export function rubyGroupOf(ruby: VDTRuby): string | undefined {
  const id = (ruby as VDTRuby & { id?: unknown }).id;
  return typeof id === 'string' || typeof id === 'number' ? String(id) : undefined;
}

export type RawItem = Extract<InlineItem, { t: 'raw' }>;

/** Joins `next`, a `<ruby>` of one base, to `last` when it holds bases of
 *  the same annotation with the same link: the bases of a jukugo word, on
 *  one line or across a line break (the ids are a block's, and a sink
 *  reads one block). Whether it did. */
export function joinRuby(last: RawItem, next: RawItem): boolean {
  if (next.ruby === undefined || last.ruby !== next.ruby || linkKey(last.link) !== linkKey(next.link) || last.lvl !== next.lvl) return false;
  last.xhtml = last.xhtml.replace(/<\/ruby>$/, next.xhtml.replace(/^<ruby[^>]*>/, ''));
  return true;
}

/** A ruby base and its reading as a `<ruby>` of its own. */
export function rubyOf(seg: VDTLineSegment, ctx: InlineContext): string {
  const { position, text } = seg.ruby!;
  const cls = [position === 'under' ? 'pt-ruby-under' : position === 'right' ? 'pt-ruby-right' : '', /[㄀-ㄯㆠ-ㆿ]/.test(text) ? 'pt-ruby-zhuyin' : ''].filter(Boolean).join(' ');
  // No <rp> fallback brackets: EPUB 3.3 discourages them (EPUBCheck HTM_055).
  return `<ruby${cls ? ` class="${cls}"` : ''}>${rubyPair(seg, ctx)}</ruby>`;
}
