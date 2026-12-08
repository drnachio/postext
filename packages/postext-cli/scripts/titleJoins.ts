// The keys that make a chapter's title long and unmake it (#1864), for
// `check-ahead.ts --editing`: in every chapter whose title an opener band
// paints, Backspace at the start of the first paragraph joins its words to
// the title, and Enter at the join takes them down again. Each key is laid
// out ahead (`createLayoutAhead`) and compared with the build, as the
// other keys of the check are; and the joined title keeps its map, every
// offset of it with a caret on one of its lines in the band, the join's
// among them, as long as a line is high (a title without its map answers
// with a caret on the band's edge, many lines long).

import { buildDocument, caretRect, createLayoutAhead, createMeasurementCache, type PostextConfig, type PostextContent, type VDTDocument } from 'postext';

/** A heading line's attributes, written at its end (`{lead="…"}`). */
const ATTRS = / \{[^{}]*\}$/;
const PARAGRAPH = /^[\p{L}\p{N}«“"¿¡(]/u;

export interface TitleJoins {
  /** Chapters whose title a band paints, and keys pressed in them. */
  chapters: number;
  keys: number;
  /** Laid out ahead, and of those, the ones that differ from the build. */
  ahead: number;
  differ: string[];
  /** Offsets of a joined title with no caret, or one as tall as the band. */
  carets: string[];
}

/** The keys in one chapter: the text before each and the edit. */
function keysOf(markdown: string): { joined: string; keys: Array<{ before: string; edit: { start: number; end: number; text: string } }>; title: [number, number] } | undefined {
  const lines = markdown.split('\n');
  let i = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  while (i < lines.length && lines[i] === '') i++;
  const head = lines[i];
  if (!head || !/^# /.test(head)) return undefined;
  let j = i + 1;
  while (j < lines.length && lines[j] === '') j++;
  // The first paragraph, a single line of text right after the heading.
  const para = lines[j];
  if (!para || !PARAGRAPH.test(para) || (lines[j + 1] ?? '') !== '') return undefined;
  const headStart = lines.slice(0, i).reduce((n, l) => n + l.length + 1, 0);
  const paraStart = lines.slice(0, j).reduce((n, l) => n + l.length + 1, 0);
  const attrs = ATTRS.exec(head)?.[0] ?? '';
  const titleEnd = headStart + head.length - attrs.length;
  // Backspace at the start of the paragraph: its words go up to the title,
  // the heading's attributes stay at the line's end.
  const join = { start: titleEnd, end: paraStart + para.length, text: para + attrs };
  const joined = markdown.slice(0, join.start) + join.text + markdown.slice(join.end);
  // Enter at the join: the words go down again.
  const enter = { start: titleEnd, end: titleEnd + para.length + attrs.length, text: markdown.slice(titleEnd, paraStart + para.length) };
  const keys = [{ before: markdown, edit: join }, { before: joined, edit: enter }];
  // Backspace as a plain editor sends it: the line feeds alone. With
  // attributes they become words of the title.
  if (attrs) keys.push({ before: markdown, edit: { start: headStart + head.length, end: paraStart, text: '' } });
  return { joined, keys, title: [headStart + 2, titleEnd + para.length] };
}

const apply = (markdown: string, edit: { start: number; end: number; text: string }): string => markdown.slice(0, edit.start) + edit.text + markdown.slice(edit.end);

export function checkTitleJoins(
  chapters: readonly string[],
  content: Omit<PostextContent, 'markdown'>,
  config: PostextConfig,
  difference: (a: unknown, b: unknown, at?: string) => string | undefined,
): TitleJoins {
  const out: TitleJoins = { chapters: 0, keys: 0, ahead: 0, differ: [], carets: [] };
  chapters.forEach((markdown, at) => {
    const found = keysOf(markdown);
    if (!found) return;
    const cache = createMeasurementCache();
    const build = (text: string): VDTDocument => buildDocument({ ...content, markdown: text }, config, cache);
    const doc = build(markdown);
    if (!doc.pages[0]?.openerBand?.blocks.some((b) => b.kind === 'text' && b.sourceMap)) return;
    out.chapters++;
    const forecast = createLayoutAhead({ content, config, budget: 1e6 });
    for (const { before, edit } of found.keys) {
      out.keys++;
      const shown = before === markdown ? doc : build(before);
      // Idle after the layout before: the caret's paragraph readied.
      forecast.edit(shown, before, { start: edit.start, end: edit.start, text: '' });
      const next = forecast.edit(shown, before, edit);
      if (!next.document) continue;
      out.ahead++;
      const built = build(apply(before, edit));
      const d = difference(next.document.pages, built.pages, 'pages') ?? difference(next.document.blocks, built.blocks, 'blocks');
      if (d) out.differ.push(`chapter ${at + 1}, at ${edit.start}: ${d.slice(0, 160)}`);
    }
    // The joined title: it keeps its map, and every offset has a caret on
    // one of its lines, as long as a line is high. A title without its map
    // answers every offset with a caret on the band's edge, many lines long.
    const joined = build(found.joined);
    const title = joined.pages[0]?.openerBand?.blocks.find((b) => b.kind === 'text' && b.sourceMap && b.sourceStart !== undefined && b.sourceStart <= found.title[0] && found.title[1] <= b.sourceEnd!);
    const [from, to] = found.title;
    if (!title || title.kind !== 'text') {
      out.carets.push(`chapter ${at + 1}: the joined title has no map`);
      return;
    }
    const lines = title.lines;
    const pitch = lines.length > 1 ? Math.abs(lines[1]!.baselineY - lines[0]!.baselineY) : title.bbox.height;
    for (let offset = from; offset <= to; offset++) {
      const c = caretRect(joined, offset);
      const length = c ? Math.hypot(c.to.x - c.from.x, c.to.y - c.from.y) : Infinity;
      if (!c || length > pitch * 1.5) {
        if (out.carets.length < 6) out.carets.push(`chapter ${at + 1}, offset ${offset}: ${c ? `a caret ${Math.round(length)} px long, lines ${Math.round(pitch)} px apart` : 'no caret'}`);
        else out.carets.push('');
      }
    }
  });
  return out;
}
