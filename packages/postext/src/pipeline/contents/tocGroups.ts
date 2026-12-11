// The blocks of a contents kept together (#850): a head row and the rows
// under it, and the head row repeated where a cut block goes on (split out
// of toc.ts with the lists of resources, #1949).

import type { ContentBlock, TocBlockInfo, TocGroupInfo } from '../../parse/index.js';
import { suffixJoiner } from '../../parse/inlineFormatting.js';
import type { ResolvedConfig } from '../../vdt.js';

/** One row of an expanded contents, before its blocks are grouped. */
export interface TocRow {
  block: ContentBlock;
  /** `0` for a part row, the heading level for an entry; undefined for a
   *  page break between parts. */
  rank?: number;
}

/**
 * The rows of a contents with its blocks marked (#850): a head row (rank
 * `head`: `0` a part row, else an entry of that level) and every row under
 * it down to the next row of the same or a higher rank. A part row right
 * above a heading head goes with its block, as its first row. With
 * `toc.groups.continuation.enabled`, a repeat of the head row with the
 * continuation mark stands before every entry under it: the layout sets
 * it only where a cut block goes on in a fresh column, and skips it
 * everywhere else. A head with nothing under it makes no block.
 */
export function groupTocRows(rows: readonly TocRow[], head: number, resolved: ResolvedConfig, groupIds: { next: number }): ContentBlock[] {
  const groups = resolved.toc.groups;
  // Each block: the index of its first row, its head row, its last row.
  const spans: { first: number; head: number; last: number }[] = [];
  let open: { first: number; head: number; last: number } | undefined;
  for (let i = 0; i < rows.length; i++) {
    const rank = rows[i]!.rank;
    if (rank === undefined) continue;
    if (rank === head) {
      if (open && open.last > open.head) spans.push(open);
      const prev = i > 0 ? rows[i - 1] : undefined;
      // A part row right above a heading head opens the block with it.
      const lead = head > 0 && prev?.rank === 0 ? i - 1 : i;
      open = { first: lead, head: i, last: i };
    } else if (rank < head) {
      if (open && open.last > open.head) spans.push(open);
      open = undefined;
    } else if (open) {
      open.last = i;
    }
  }
  if (open && open.last > open.head) spans.push(open);
  const byRow = new Map<number, { id: number; span: { first: number; head: number; last: number } }>();
  for (const span of spans) {
    const id = groupIds.next++;
    for (let i = span.first; i <= span.last; i++) byRow.set(i, { id, span });
  }
  const mark = groups.continuation.mark.trim();
  const out: ContentBlock[] = [];
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i]!;
    const at = byRow.get(i);
    if (!at || !row.block.toc) { out.push(row.block); continue; }
    const headBlock = rows[at.span.head]!.block;
    const title = headBlock.toc!.kind === 'part' ? (headBlock.toc!.title ?? '') : headBlock.text;
    const group: TocGroupInfo = {
      id: at.id,
      role: i === at.span.head ? 'head' : 'member',
      ...(i === at.span.first ? { lead: true as const } : {}),
      minEntries: groups.minEntriesAfterHead,
      title,
    };
    // The repeated head row, before each entry under the head.
    if (groups.continuation.enabled && i > at.span.head && row.rank !== 0) {
      out.push(continuationRow(headBlock, mark, { ...group, role: 'continuation' }));
    }
    out.push({ ...row.block, toc: { ...row.block.toc, group } });
  }
  return out;
}

/** The head row `head` repeated at the top of the column a cut block goes
 *  on in: its number and title, then `mark` (in italics, after a space or
 *  solid after a wide character), with no leader and no page label. */
function continuationRow(head: ContentBlock, mark: string, group: TocGroupInfo): ContentBlock {
  const info = head.toc!;
  const rest: TocBlockInfo = { ...info };
  delete rest.pageLabel;
  delete rest.subtitle;
  delete rest.breakBefore;
  if (info.kind === 'part') {
    const title = info.title ?? '';
    const joined = mark.length === 0 ? title : `${title}${title.length > 0 ? suffixJoiner(mark) : ''}${mark}`;
    return { ...head, toc: { ...rest, title: joined, group } };
  }
  if (mark.length === 0) return { ...head, toc: { ...rest, group } };
  const tail = `${head.text.length > 0 ? suffixJoiner(mark) : ''}${mark}`;
  return {
    ...head,
    text: head.text + tail,
    spans: [...head.spans, { text: tail, bold: false, italic: true }],
    sourceMap: [...head.sourceMap, ...new Array<number>(tail.length).fill(head.sourceStart)],
    toc: { ...rest, group },
  };
}
