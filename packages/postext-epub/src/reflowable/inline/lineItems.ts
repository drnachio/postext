// One laid-out line as inline items.

import type { VDTLine, VDTLineSegment } from 'postext';
import type { Format, InlineItem } from '../model.js';
import { RULES, isSynthSmallCaps, markSpace, ruledPieces, ruledSpace } from '../ruled.js';
import { fontPx } from './text.js';
import type { InlineContext } from './context.js';
import { formatOf } from './format.js';
import { linkOf } from './links.js';
import { afterQuestion, tcyRuns } from './cjk.js';
import { rubyGroupOf, type RawItem, joinRuby } from './ruby.js';
import { rawOf } from './raw.js';

/** The glossary use (#1988) a space at `i` lies inside: the one of the
 *  words on both sides of it, if they share one. */
function glossSpace(segs: readonly VDTLineSegment[], i: number): Format['gloss'] {
  const before = segs[i - 1]?.gloss;
  const after = segs[i + 1]?.gloss;
  if (!before || !after || before.n !== after.n) return undefined;
  return { role: before.role, n: before.n, ...(before.expansion !== undefined ? { expansion: before.expansion } : {}) };
}

/** `text` (which starts at `start` in its segment's text) without the
 *  characters at `offsets` (into the segment's text, ascending). */
function dropOffsets(text: string, offsets: readonly number[], start: number): string {
  let out = '';
  let last = 0;
  for (const offset of offsets) {
    const i = offset - start;
    if (i < last || i >= text.length) continue;
    out += text.slice(last, i);
    last = i + 1;
  }
  return out + text.slice(last);
}

/** The text items of one line, in logical order. */
export function lineItems(line: VDTLine, ctx: InlineContext, segments = line.segments): InlineItem[] {
  const out: InlineItem[] = [];
  const segs = segments ?? (line.text ? [{ kind: 'text', text: line.text, width: 0 } as VDTLineSegment] : []);
  // A line the engine read for directions (#369) gives each segment its
  // embedding level: odd when `rtl`, `level` when past 1, else 0. Lines
  // with no right-to-left run carry none, and their items none either.
  const bidi = (line.segments ?? segs).some((s) => s.rtl || s.level !== undefined);
  const lvlOf = (seg: VDTLineSegment): { lvl?: number } => (bidi ? { lvl: seg.level ?? (seg.rtl ? 1 : 0) } : {});
  // The tatweels kashida justification inserted (#375) are print
  // justification: a reading system justifies the text itself. A tatweel
  // the author typed is not among a segment's `kashida` offsets and stays.
  // A line counted as stretched with no offsets on its segments comes from
  // a layout older than the offsets: every tatweel on it goes. (The whole
  // line decides: `segments` may be a part of it, a poem's hemistich.)
  const offsets = (line.segments ?? segs).some((s) => s.kashida !== undefined && s.kashida.length > 0);
  let first = true;
  // Where the part before the next tab starts (#622).
  let partFrom = 0;
  for (const [i, seg] of segs.entries()) {
    // A tab at its stop (#622): the stop, its leader read off the segment
    // after it; the leader and the gap after it are print only.
    if (seg.tab) {
      const leader = segs[i + 1]?.leader;
      const more = segs.some((s, j) => j > i && s.tab !== undefined);
      const fill = leader !== undefined || (seg.tab.align !== 'start' && !more);
      let width = 0;
      for (let k = partFrom; k <= i; k++) if (!segs[k]!.leader) width += segs[k]!.width;
      out.push({ t: 'tab', fill, ...(leader ? { leader } : {}), ...(ctx.basePx > 0 ? { minEm: width / ctx.basePx, ...(!fill && seg.tab.align !== 'start' ? { align: seg.tab.align, atEm: seg.tab.at / ctx.basePx } : {}) } : {}) });
      partFrom = i + 1;
      continue;
    }
    if (seg.leader || (line.tabbed && seg.kind === 'space' && seg.text === '')) {
      partFrom = i + 1;
      continue;
    }
    const link = linkOf(seg, ctx);
    const raw = rawOf(seg, ctx);
    if (raw !== undefined) {
      // The bases of one annotation share a `<ruby>`, their readings
      // alternating with them (#428).
      const group = seg.ruby && raw.startsWith('<ruby') ? rubyGroupOf(seg.ruby) : undefined;
      // Chip placeholders (\uE1A0) are PUA/LTR; omit their placeholder bidi level (#2266).
      const item: RawItem = { t: 'raw', xhtml: raw, ...(link ? { link } : {}), ...(seg.chip ? {} : lvlOf(seg)), ...(group !== undefined ? { ruby: group } : {}) };
      const last = out[out.length - 1];
      if (!(last?.t === 'raw' && joinRuby(last, item))) out.push(item);
      first = false;
      continue;
    }
    if (seg.kind === 'space') {
      // The one-em space after a Japanese ？ or ！ (#418) is space the
      // text needs; a Han–Latin space or a ruby gap is the print's
      // spacing, which a reading system makes itself.
      const aki = ctx.spaceAfterQuestion === true && seg.autospace === true && afterQuestion(segs, i) ? '\u3000' : '';
      const text = seg.labelTab ? ' ' : seg.text.length > 0 ? seg.text : seg.autospace ? aki : ' ';
      // Bridge spaces inside struck/underlined runs, glossary uses (#1988) and highlight marks (#2273).
      const fmt: Format = {};
      for (const key of RULES) if (ruledSpace(segs, i, key)) fmt[key] = true;
      const gloss = glossSpace(segs, i);
      if (gloss) {
        const a = segs[i - 1]?.runs?.at(-1) ?? segs[i - 1], b = segs[i + 1]?.runs?.[0] ?? segs[i + 1];
        fmt.gloss = gloss; if (a?.italic && b?.italic) fmt.italic = true; if (a?.bold && b?.bold) fmt.bold = true;
      }
      const mark = markSpace(segs, i); if (mark) fmt.mark = mark;
      if (text) out.push({ t: 'text', text, fmt, ...(link ? { link } : {}), ...lvlOf(seg) });
      continue;
    }
    if (seg.kind !== 'text') continue;
    const runs = seg.runs && seg.runs.length > 0 ? seg.runs : [{ text: seg.text, bold: seg.bold, italic: seg.italic }];
    // Where each run starts in the segment's text (kashida offsets).
    let at = 0;
    for (const run of runs) {
      let text = run.text;
      const start = at;
      at += run.text.length;
      if (offsets) {
        if (seg.kashida) text = dropOffsets(text, seg.kashida, start);
      } else if (line.kashida) {
        text = text.replace(/ـ/g, '');
      }
      // Drop the repeated hyphen of a compound broken at its hyphen ("vencer-" | "-se").
      if (first && line.repeatedHyphen) text = text.replace(/^-/, '');
      first = false;
      if (!text) continue;
      const sameText = text === run.text;
      const fmt = formatOf(run, seg, ctx);
      if (isSynthSmallCaps(seg, text, ctx.basePx, fontPx(seg.fontString))) { text = text.toLowerCase(); fmt.smallCaps = true; }
      const pieces = sameText ? ruledPieces(seg, text, start, fmt) : undefined;
      if (pieces) {
        for (const [part, f] of pieces) out.push({ t: 'text', text: part, fmt: f, ...(link ? { link } : {}), ...lvlOf(seg) });
        continue;
      }
      if (ctx.tcy && !fmt.tcy && !fmt.orientation) {
        for (const [part, cell] of tcyRuns(text, ctx.tcy)) {
          out.push({ t: 'text', text: part, fmt: cell ? { ...fmt, tcy: true } : fmt, ...(link ? { link } : {}), ...lvlOf(seg) });
        }
        continue;
      }
      out.push({ t: 'text', text, fmt, ...(link ? { link } : {}), ...lvlOf(seg) });
    }
  }
  return out;
}
